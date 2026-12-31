use crate::gui::{Driver, Result};
use serde_json::{Value, json};

pub(super) fn verify(driver: &Driver) -> Result<Value> {
    Ok(json!({
        "rail": rail(driver)?,
        "zoom": zoom(driver)?,
        "roi_resize": roi_resize(driver)?,
        "rulers": rulers(driver)?,
        "donate": donate(driver)?,
    }))
}

const POINTER: &str = r#"
    const emit=(target,type,x,y,buttons)=>target.dispatchEvent(new PointerEvent(type,{
        bubbles:true,cancelable:true,isPrimary:true,pointerType:'mouse',pointerId:1,
        button:0,buttons,clientX:x,clientY:y
    }));
    const drag=(start,x,y,endX,endY)=>{
        emit(start,'pointerdown',x,y,1);
        emit(window,'pointermove',endX,endY,1);
        emit(window,'pointerup',endX,endY,0);
    };
"#;

fn rail(driver: &Driver) -> Result<Value> {
    let width = "return document.querySelector('#canvas-tools').getBoundingClientRect().width;";
    let before = driver.script(width)?;
    driver.script(&format!(
        "{POINTER} const s=document.querySelector('#canvas-tools-resize'),r=s.getBoundingClientRect();drag(s,r.left+2,r.top+20,r.left+86,r.top+20);return true;"
    ))?;
    driver.wait(&format!("const t=document.querySelector('#canvas-tools');return t.getBoundingClientRect().width>{before}+35&&[...t.querySelectorAll('.tool-label')].some(l=>l.getClientRects().length&&getComputedStyle(l).visibility==='visible'&&l.textContent.trim()==='Region');"),5)?;
    let expanded = driver.script(width)?;
    let separation = driver.script(
        "const dock=document.querySelector('#tools-dock')?.getBoundingClientRect(),preview=document.querySelector('.preview-shell')?.getBoundingClientRect();return {dockRight:dock?.right??null,previewLeft:preview?.left??null,outside:!!dock&&!!preview&&dock.right<=preview.left+1};",
    )?;
    if separation["outside"] != true {
        return Err(
            format!("Tools dock overlaps or sits inside preview shell: {separation}").into(),
        );
    }
    driver.script("document.querySelector('#canvas-tools-resize').dispatchEvent(new MouseEvent('dblclick',{bubbles:true}));return true;")?;
    driver.wait(&format!("const t=document.querySelector('#canvas-tools');return Math.abs(t.getBoundingClientRect().width-{before})<1&&![...t.querySelectorAll('.tool-label')].some(l=>l.getClientRects().length&&getComputedStyle(l).visibility==='visible');"),5)?;
    // Wait until ResizeObserver settles `.frame` width across two checks so zoom() sees a stable baseline.
    let mut prev_frame_w = driver
        .script("return document.querySelector('.frame')?.getBoundingClientRect().width ?? 0;")?;
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let next_frame_w = driver.script(
            "return document.querySelector('.frame')?.getBoundingClientRect().width ?? 0;",
        )?;
        if (next_frame_w.as_f64().unwrap_or(-1.0) - prev_frame_w.as_f64().unwrap_or(-2.0)).abs()
            < 0.5
        {
            break;
        }
        prev_frame_w = next_frame_w;
    }
    Ok(
        json!({"before":before,"expanded":expanded,"separation":separation,"restored":driver.script(width)?}),
    )
}

const ZOOM: &str = "const f=document.querySelector('.frame'),v=document.querySelector('.preview-viewport'),r=f.getBoundingClientRect();return {percent:parseFloat(f.style.getPropertyValue('--zoom-width')),width:r.width,x:r.x,y:r.y,scroll:[v.scrollLeft,v.scrollTop]};";

fn zoom(driver: &Driver) -> Result<Value> {
    driver.select("#preview-zoom", "200")?;
    driver.wait("return document.querySelector('#preview-zoom')?.value==='200' && parseFloat(document.querySelector('.frame').style.getPropertyValue('--zoom-width'))===200;",5)?;
    driver.click("#zoom-tool-toggle")?;
    let before = driver.script(ZOOM)?;
    driver.script(r#"
        const f=document.querySelector('.frame'),r=document.querySelector('.preview-viewport').getBoundingClientRect();
        const point={bubbles:true,cancelable:true,button:0,buttons:1,clientX:r.left+r.width/2,clientY:r.top+r.height/2};
        f.dispatchEvent(new MouseEvent('mousedown',point));
        window.dispatchEvent(new MouseEvent('mousemove',{...point,clientX:point.clientX+1}));return true;
    "#)?;
    let stationary = driver.script(ZOOM)?;
    if stationary != before {
        return Err(
            format!("Scrubby Zoom jumped at pointer-down: {before} -> {stationary}").into(),
        );
    }
    driver.script(r#"
        const r=document.querySelector('.preview-viewport').getBoundingClientRect();
        const point={bubbles:true,cancelable:true,button:0,buttons:1,clientX:r.left+r.width/2+240,clientY:r.top+r.height/2};
        window.dispatchEvent(new MouseEvent('mousemove',point));
        window.dispatchEvent(new MouseEvent('mouseup',{...point,buttons:0}));return true;
    "#)?;
    driver.wait("return parseFloat(document.querySelector('.frame').style.getPropertyValue('--zoom-width'))>400;",5)?;
    let scrubbed = driver.script(ZOOM)?;
    for percent in ["10000", "1"] {
        driver.select("#preview-zoom", percent)?;
        driver.wait(&format!("return document.querySelector('#preview-zoom')?.value==='{percent}'&&parseFloat(document.querySelector('.frame').style.getPropertyValue('--zoom-width'))==={percent};"),5)?;
    }
    driver.click("#tool-reset-view")?;
    driver.wait("const v=document.querySelector('.preview-viewport'),f=document.querySelector('.frame');return document.querySelector('#preview-zoom')?.value==='fit'&&parseFloat(f.style.getPropertyValue('--zoom-width'))===100&&v.scrollLeft===0&&v.scrollTop===0;",5)?;
    driver.click("#tool-select")?;
    Ok(
        json!({"before":before,"pointer_down":stationary,"scrubbed":scrubbed,"limits":[10000,1],"fit":driver.script(ZOOM)?}),
    )
}

fn roi_resize(driver: &Driver) -> Result<Value> {
    let mut samples = Vec::new();
    for (shift, alt) in [(true, false), (false, true)] {
        driver.click(".roi:not(.excluded) .roi-pick")?;
        let read = "const s=document.querySelector('.roi.selected:not(.excluded)').style;return [s.left,s.top,s.width,s.height].map(parseFloat);";
        let before: [f64; 4] = serde_json::from_value(driver.script(read)?)?;
        driver.script(&format!(r#"
            const r=document.querySelector('.roi.selected:not(.excluded)').getBoundingClientRect();
            const h=document.querySelector('.roi.selected:not(.excluded) [data-handle=se]');
            const p={{bubbles:true,cancelable:true,button:0,buttons:1,clientX:r.right,clientY:r.bottom,shiftKey:{shift},altKey:{alt}}};
            const q={{...p,clientX:r.right-r.width*.34,clientY:r.bottom-r.height*.12}};
            h.dispatchEvent(new MouseEvent('mousedown',p));
            window.dispatchEvent(new MouseEvent('mousemove',q));
            window.dispatchEvent(new MouseEvent('mouseup',{{...q,buttons:0}}));return true;
        "#))?;
        driver.wait(&format!("const s=document.querySelector('.roi.selected:not(.excluded)').style;return Math.abs(parseFloat(s.width)-{})>1;",before[2]),5)?;
        let after: [f64; 4] = serde_json::from_value(driver.script(read)?)?;
        let aspect_error = (after[2] / before[2] - after[3] / before[3]).abs();
        let center_error = |axis| -> f64 {
            let axis: usize = axis;
            let [a, b] = [before, after];
            (a[axis] + a[axis + 2] / 2.0 - b[axis] - b[axis + 2] / 2.0).abs()
        };
        if (shift && aspect_error > 0.01)
            || (alt && (center_error(0) > 0.15 || center_error(1) > 0.15))
        {
            return Err(format!(
                "Shift/Alt resize failed: Shift={shift} Alt={alt} {before:?} -> {after:?}"
            )
            .into());
        }
        samples.push(json!({"shift":shift,"alt":alt,"before":before,"after":after}));
        driver.click("#header-undo")?;
        driver.wait(&format!(r#"
            return [...document.querySelectorAll('.roi:not(.excluded)')].some(e=>[e.style.left,e.style.top,e.style.width,e.style.height].map(parseFloat).every((n,i)=>Math.abs(n-{before:?}[i])<.01));
        "#),5)?;
    }
    let select_drag = driver.script(r#"
        const f=document.querySelector('.frame'),r=f.getBoundingClientRect();
        const count=()=>document.querySelectorAll('.roi').length;
        const before=count(),p={bubbles:true,button:0,buttons:1,clientX:r.left+r.width*.18,clientY:r.top+r.height*.18};
        const q={...p,clientX:r.left+r.width*.48,clientY:r.top+r.height*.36};
        f.dispatchEvent(new MouseEvent('mousedown',p));
        window.dispatchEvent(new MouseEvent('mousemove',q));
        const draft=!!document.querySelector('.roi-draft');
        window.dispatchEvent(new MouseEvent('mouseup',{...q,buttons:0}));
        return {before,draft};
    "#)?;
    if select_drag["draft"] != false
        || driver.script("return document.querySelectorAll('.roi').length;")?
            != select_drag["before"]
    {
        return Err(format!("Select created a region on empty canvas: {select_drag}").into());
    }
    Ok(json!({"resize":samples,"select_does_not_draw":true}))
}

fn rulers(driver: &Driver) -> Result<Value> {
    let visible = "return ['#ruler-top','#ruler-left'].every(s=>document.querySelector(s)?.getClientRects().length);";
    let hidden = "return !document.querySelector('#ruler-top')?.getClientRects().length&&!document.querySelector('#ruler-left')?.getClientRects().length;";
    let shortcut = "const t=document.querySelector('.preview-viewport');t.focus();t.dispatchEvent(new KeyboardEvent('keydown',{key:'r',code:'KeyR',ctrlKey:true,bubbles:true,cancelable:true}));return true;";
    driver.wait(hidden, 5)?;
    driver.click("#menu-trigger-view")?;
    driver.click("#menu-view-rulers")?;
    driver.wait(visible, 5)?;
    driver.script(shortcut)?;
    driver.wait(hidden, 5)?;
    driver.script(shortcut)?;
    driver.wait(visible, 5)?;
    let units = ["px", "mm", "cm", "in", "pt", "pc", "%"];
    for (index, unit) in units.into_iter().cycle().take(8).enumerate() {
        if index > 0 {
            driver.click("#ruler-unit-btn")?;
        }
        driver.wait(
            &format!(
                "return document.querySelector('#ruler-unit-btn')?.textContent.trim()==='{unit}';"
            ),
            5,
        )?;
    }
    driver.script(&format!(
        r#"
        {POINTER}
        const f=document.querySelector('.frame').getBoundingClientRect();
        const top=document.querySelector('#ruler-top'),left=document.querySelector('#ruler-left');
        const x=f.left+f.width*.45,y=f.top+f.height*.4;
        drag(top,x,top.getBoundingClientRect().top+2,x,y);
        drag(left,left.getBoundingClientRect().left+2,y,x,y);return true;
    "#
    ))?;
    driver.wait("return ['horizontal','vertical'].every(axis=>document.querySelectorAll('.canvas-guide.'+axis+':not(.draft)').length===1&&document.querySelector('.canvas-guide.'+axis+':not(.draft)').getClientRects().length);",5)?;
    driver.click("#menu-trigger-view")?;
    driver.click("#menu-view-clear-guides")?;
    driver.wait("return !document.querySelector('.canvas-guide');", 5)?;
    driver.script(shortcut)?;
    driver.wait(hidden, 5)?;
    driver.wait(
        "const s=document.querySelector('.preview-shell'),v=document.querySelector('.preview-viewport');\
         return !!s&&!!v&&!s.classList.contains('has-rulers')&&Math.abs(v.getBoundingClientRect().width-s.clientWidth)<2&&Math.abs(v.getBoundingClientRect().height-s.clientHeight)<2;",
        5,
    )?;
    Ok(
        json!({"units":units,"guides":["horizontal","vertical"],"cleared":true,"menu_and_shortcut":true}),
    )
}

fn donate(driver: &Driver) -> Result<Value> {
    const GEOMETRY: &str = r#"
        const v=document.querySelector('.preview-viewport'),r=v.getBoundingClientRect(),root=document.documentElement;
        return [r.x,r.y,r.width,r.height,v.scrollLeft,v.scrollTop,root.clientWidth,root.clientHeight,root.scrollWidth,root.scrollHeight,scrollX,scrollY];
    "#;
    let expected = include_str!("../../README.md")
        .split_once("\n## Donate\n")
        .ok_or("README is missing its Donate section")?
        .1
        .lines()
        .filter_map(|row| {
            let (_, address) = row.rsplit_once(" | `")?;
            address.strip_suffix("` |")
        })
        .collect::<Vec<_>>();
    if expected.len() != 8 {
        return Err("README Donate must contain eight addresses".into());
    }
    let before = driver.script(GEOMETRY)?;
    driver.click("#menu-trigger-help")?;
    driver.click("#menu-help-donate")?;
    driver.wait("const d=document.querySelector('#donate-dialog[open]');return !!d?.getClientRects().length&&d.contains(document.activeElement);",5)?;
    let actual = driver.script("return [...document.querySelectorAll('#donate-dialog .donate-table tbody tr')].map(row=>row.querySelector('code')?.textContent.trim());")?;
    if actual != json!(expected) {
        return Err(
            format!("Donate dialog addresses or row order differ from README: {actual}").into(),
        );
    }
    let open = driver.script(GEOMETRY)?;
    // Synthetic Escape has no native default action. Deliver the browser's cancel event separately.
    let escape = driver.script(r#"
        const dialog=document.querySelector('#donate-dialog[open]');
        const key=new KeyboardEvent('keydown',{key:'Escape',code:'Escape',bubbles:true,cancelable:true});
        document.activeElement.dispatchEvent(key);
        if (!key.defaultPrevented && dialog.open) dialog.dispatchEvent(new Event('cancel',{cancelable:true}));
        return {prevented:key.defaultPrevented};
    "#)?;
    driver.wait("return !document.querySelector('#donate-dialog[open]');", 5)?;
    let closed = driver.script(GEOMETRY)?;
    if escape["prevented"] != false || before != open || before != closed {
        return Err(format!("Donate shifted the viewport or intercepted native Escape: {before}, {open}, {closed}, {escape}").into());
    }
    Ok(
        json!({"addresses":actual,"viewport":closed,"escape":"synthetic keydown and browser cancel handler"}),
    )
}
