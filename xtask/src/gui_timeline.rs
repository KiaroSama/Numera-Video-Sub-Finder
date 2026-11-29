use super::gui::{Driver, Result};
use serde_json::{Value, json};
use std::path::Path;

const IDLE: &str =
    "return document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false';";

fn seek(driver: &Driver, at_ms: u64) -> Result<()> {
    driver.script(&format!("const input=document.querySelector('#preview-timeline');input.value=String({at_ms});input.dispatchEvent(new Event('change',{{bubbles:true}}));return true;"))?;
    driver.wait(IDLE, 10)
}

fn selected(driver: &Driver) -> Result<Value> {
    driver.script("return {start:Number(document.querySelector('#timeline-start').value),end:Number(document.querySelector('#timeline-end').value),selection:document.querySelector('#timeline-selection').value};")
}

fn key(driver: &Driver, selector: &str, key: &str) -> Result<Value> {
    driver.script(&format!(
        r#"
        const target=document.querySelector({});target.focus();
        const event=new KeyboardEvent('keydown',{{key:{},bubbles:true,cancelable:true}});
        target.dispatchEvent(event);return {{key:event.key,prevented:event.defaultPrevented}};
    "#,
        serde_json::to_string(selector)?,
        serde_json::to_string(key)?
    ))
}

/// Deliver pointer-shaped DOM events to the real handler without changing application state.
fn drag(driver: &Driver, selector: &str, fraction: f64, cancel: bool) -> Result<Value> {
    driver.script(&format!(r#"
        const target=document.querySelector({});target.scrollIntoView({{block:'nearest'}});
        const box=target.getBoundingClientRect(),canvas=document.querySelector('.ocr-timeline-canvas').getBoundingClientRect();
        const x=Math.round((box.left+box.right)/2),y=Math.round((box.top+box.bottom)/2);
        const end=Math.round(x+canvas.width*{fraction});
        const event=(name,point,buttons)=>new MouseEvent(name,{{clientX:point,clientY:y,button:0,buttons,bubbles:true,cancelable:true}});
        target.dispatchEvent(event('mousedown',x,1));
        window.dispatchEvent(event('mousemove',end,1));
        if({cancel}){{
            const control=document.querySelector('#timeline-scroll');control.focus();
            control.dispatchEvent(new KeyboardEvent('keydown',{{key:'Escape',bubbles:true,cancelable:true}}));
        }}
        window.dispatchEvent(event('mouseup',end,0));
        return {{selector:{},startX:x,endX:end,width:canvas.width,cancelled:{cancel}}};
    "#, serde_json::to_string(selector)?, serde_json::to_string(selector)?))
}

fn screenshot(driver: &Driver, output: &Path) -> Result<()> {
    driver.script("document.querySelector('#ocr-timeline-editor').scrollIntoView({block:'center'});return true;")?;
    let screenshot = driver.request(reqwest::Method::GET, "/screenshot", json!({}))?;
    std::fs::write(
        output.join("ocr-timeline.png"),
        super::gui::decode_base64(screenshot.as_str().ok_or("Missing timeline screenshot")?)?,
    )?;
    Ok(())
}

/// Exercise the real workbench, then restore setup before the existing OCR witness.
pub fn verify(driver: &Driver, output: &Path) -> Result<()> {
    let baseline = driver.script("return {position:Number(document.querySelector('#preview-timeline').value),segments:document.querySelectorAll('.ocr-timeline-segment').length,scroll:document.querySelector('.source-panel').scrollTop,globalStart:document.querySelector('#range-start').value,globalEnd:document.querySelector('#range-end').value};")?;
    if baseline["segments"] != 0 {
        return Err("Timeline witness requires the legacy empty timeline".into());
    }
    driver.click("#timeline-add")?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===1&&document.querySelector('#timeline-enabled')?.checked===true&&document.querySelector('#header-save')?.getAttribute('aria-label')==='Save unsaved changes';", 5)?;
    driver.click("#timeline-invert")?;
    driver.wait("return document.querySelector('#timeline-invert')?.checked===true&&document.querySelector('.frame.editable')?.getAttribute('data-ocr-inverted')==='true';", 5)?;
    let ruler = driver.script(r#"
        const target=document.querySelector('#timeline-ruler');target.scrollIntoView({block:'nearest'});
        const box=target.getBoundingClientRect(),x=Math.round(box.left+box.width/2),y=Math.round(box.top+box.height/2);
        target.dispatchEvent(new MouseEvent('mousedown',{clientX:x,clientY:y,button:0,buttons:1,bubbles:true,cancelable:true}));
        window.dispatchEvent(new MouseEvent('mouseup',{clientX:x,clientY:y,button:0,buttons:0,bubbles:true,cancelable:true}));
        return {expected:Math.round((x-box.left)/box.width*(Number(document.querySelector('#preview-timeline').max)+1)),width:box.width};
    "#)?;
    driver.wait("const value=Number(document.querySelector('#preview-timeline').value);return value>0&&value<Number(document.querySelector('#preview-timeline').max)&&document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false';", 10)?;
    let split_at =
        driver.script("return Number(document.querySelector('#preview-timeline').value);")?;
    let actual = split_at.as_u64().ok_or("Missing playhead time")?;
    let requested = ruler["expected"].as_u64().ok_or("Missing ruler time")?;
    let frame_duration = driver
        .script("return Number(document.querySelector('.preview-shell').dataset.frameDurationMs);")?
        .as_u64()
        .filter(|duration| *duration > 0)
        .ok_or("Missing source frame duration")?;
    if actual > requested.saturating_add(1)
        || requested.saturating_sub(actual) >= frame_duration.saturating_add(1)
    {
        return Err(format!(
            "Ruler did not settle on the covering source frame: {ruler} vs {split_at}"
        )
        .into());
    }
    driver.click("#timeline-split")?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===2&&document.querySelectorAll('.ocr-timeline-segment.inverted').length===2;", 5)?;
    if selected(driver)?["start"] != split_at {
        return Err("Timeline split did not select the new right-hand source interval".into());
    }
    driver.click("#timeline-enabled")?;
    driver.wait(
        "return document.querySelectorAll('.ocr-timeline-segment.skipped').length===1;",
        5,
    )?;
    driver.click("#header-undo")?;
    driver.wait(
        "return document.querySelectorAll('.ocr-timeline-segment.skipped').length===0;",
        5,
    )?;
    driver.click("#header-redo")?;
    driver.wait(
        "return document.querySelectorAll('.ocr-timeline-segment.skipped').length===1;",
        5,
    )?;
    driver.click("#header-undo")?;
    driver.select("#timeline-selection", "0")?;
    driver.click("#timeline-snap")?;
    let before_trim = selected(driver)?;
    let trimmed_drag = drag(
        driver,
        ".ocr-timeline-clip .ocr-trim-handle.end",
        -0.1,
        false,
    )?;
    driver.wait(&format!("return Number(document.querySelector('#timeline-end').value)<{}&&!document.querySelector('#ocr-timeline-editor').classList.contains('dragging');", before_trim["end"]), 5)?;
    let trimmed = selected(driver)?;
    if trimmed["start"] != 0 || trimmed["end"].as_u64().unwrap_or(0) < 1000 {
        return Err(format!("Trim did not preserve a positive source interval: {trimmed}").into());
    }
    driver.click("#header-undo")?;
    driver.wait(
        &format!(
            "return Number(document.querySelector('#timeline-end').value)==={};",
            before_trim["end"]
        ),
        5,
    )?;
    driver.click("#header-redo")?;
    driver.wait(
        &format!(
            "return Number(document.querySelector('#timeline-end').value)==={};",
            trimmed["end"]
        ),
        5,
    )?;
    let moved_drag = drag(driver, ".ocr-timeline-segment", 0.05, false)?;
    driver.wait("return Number(document.querySelector('#timeline-start').value)>0&&!document.querySelector('#ocr-timeline-editor').classList.contains('dragging');",5)?;
    let moved = selected(driver)?;
    if moved["end"]
        .as_u64()
        .unwrap_or(0)
        .saturating_sub(moved["start"].as_u64().unwrap_or(0))
        != trimmed["end"].as_u64().unwrap_or(0)
    {
        return Err(format!("Moving a clip changed its duration: {trimmed} -> {moved}").into());
    }
    let cancelled_drag = drag(driver, ".ocr-timeline-segment", -0.03, true)?;
    driver.wait(
        "return !document.querySelector('#ocr-timeline-editor').classList.contains('dragging');",
        5,
    )?;
    if selected(driver)? != moved {
        return Err("Escape committed a cancelled clip move".into());
    }
    driver.click("#timeline-razor-tool")?;
    drag(driver, ".ocr-timeline-segment", 0.0, false)?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===3&&document.querySelectorAll('.ocr-timeline-segment.inverted').length===3;",5)?;
    let selection_key = key(driver, "#timeline-scroll", "v")?;
    driver.wait("return document.querySelector('#timeline-select-tool').getAttribute('aria-pressed')==='true';",5)?;
    if selection_key["prevented"] != true {
        return Err("Timeline selection shortcut propagated into the canvas".into());
    }
    driver.script("const input=document.querySelector('#timeline-zoom');input.value='2';input.dispatchEvent(new Event('input',{bubbles:true}));return true;")?;
    driver.wait("const s=document.querySelector('#timeline-scroll');return s.scrollWidth>s.clientWidth*1.8&&document.querySelector('#timeline-zoom').value==='2';",5)?;
    let zoom = driver.script("const s=document.querySelector('#timeline-scroll');s.scrollLeft=s.scrollWidth;return {width:s.clientWidth,scrollWidth:s.scrollWidth,scrollLeft:s.scrollLeft,outerWidth:document.documentElement.scrollWidth,viewport:innerWidth};")?;
    if zoom["scrollLeft"].as_f64().unwrap_or(0.0) <= 0.0
        || zoom["outerWidth"].as_f64().unwrap_or(f64::MAX)
            > zoom["viewport"].as_f64().unwrap_or(0.0) + 2.0
    {
        return Err(
            format!("Timeline zoom did not stay in its own scroll viewport: {zoom}").into(),
        );
    }
    driver.click("#timeline-fit")?;
    driver.wait("return document.querySelector('#timeline-zoom').value==='1'&&document.querySelector('#timeline-scroll').scrollLeft===0;",5)?;
    screenshot(driver, output)?;
    let home = key(driver, "#timeline-ruler", "Home")?;
    driver.wait("return document.querySelector('#preview-timeline').value==='0'&&document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false';",10)?;
    if home["prevented"] != true {
        return Err("The accessible timeline ruler did not consume Home".into());
    }
    driver.click("#timeline-reset")?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===0&&document.querySelector('#header-save')?.getAttribute('aria-label')==='Save'&&document.querySelector('.frame.editable')?.getAttribute('data-ocr-inverted')==='false';",5)?;
    for (start, end) in [(500, 1500), (3000, 4000)] {
        seek(driver, start)?;
        driver.click("#set-start")?;
        seek(driver, end)?;
        driver.click("#set-end")?;
        driver.click("#timeline-add")?;
        driver.wait(&format!("return Number(document.querySelector('#timeline-start').value)==={start}&&Number(document.querySelector('#timeline-end').value)==={end};"),5)?;
    }
    let marks = driver.script("return {segments:document.querySelectorAll('.ocr-timeline-segment').length,globalStart:document.querySelector('#range-start').value,globalEnd:document.querySelector('#range-end').value};")?;
    if marks["segments"] != 2
        || marks["globalStart"] != baseline["globalStart"]
        || marks["globalEnd"] != baseline["globalEnd"]
    {
        return Err(format!(
            "Adding a second I/O range changed earlier extraction coverage: {marks}"
        )
        .into());
    }
    driver.script("const input=document.querySelector('#timeline-start');input.value='1000';input.dispatchEvent(new Event('change',{bubbles:true}));return true;")?;
    driver.wait("return document.querySelector('#timeline-start').value==='3000'&&!!document.querySelector('[role=alert]')?.textContent;",5)?;
    driver.script("const input=document.querySelector('#timeline-start');input.value='3000';input.dispatchEvent(new Event('change',{bubbles:true}));return true;")?;
    driver.wait(
        "return !document.querySelector('[role=alert]')?.textContent;",
        5,
    )?;
    driver.click("#timeline-reset")?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===0&&document.querySelector('#header-save')?.getAttribute('aria-label')==='Save';",5)?;
    seek(
        driver,
        baseline["position"]
            .as_u64()
            .ok_or("Missing original playhead")?,
    )?;
    driver.script(&format!(
        "document.querySelector('.source-panel').scrollTop={};return true;",
        baseline["scroll"]
    ))?;
    std::fs::write(
        output.join("ocr-timeline.json"),
        serde_json::to_vec_pretty(&json!({
            "delivery":"programmatic DOM activation and mouse/keyboard events on real Leptos controls",
            "ruler":ruler,"split_at_ms":split_at,"trim":{"gesture":trimmed_drag,"before":before_trim,"after":trimmed},
            "move":{"gesture":moved_drag,"after":moved},"cancel":cancelled_drag,"selection_key":selection_key,
            "zoom":zoom,"home":home,"disjoint_marks":marks,
            "add":true,"invert_preview":true,"split":true,"razor":true,"disable":true,"undo_redo":true,
            "rejected_overlap_restores_input":true,"clean_reset":true,"native_picker_or_physical_drag_qualified":false
        }))?,
    )?;
    Ok(())
}
