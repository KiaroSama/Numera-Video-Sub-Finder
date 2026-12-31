use super::gui::{Driver, Result};
use serde_json::{Value, json};
use std::path::Path;

const IDLE: &str =
    "return document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false';";
const TO_MS_JS: &str = r"const toMs=v=>{const s=String(v||'').trim();if(!s)return NaN;if(/^\d+$/.test(s))return Number(s);const m=s.match(/^(\d+):(\d+):(\d+)(?:\.(\d+))?$/);return m?((+m[1]*3600+ +m[2]*60+ +m[3])*1000+Number((m[4]||'0').padEnd(3,'0').slice(0,3))):NaN;};";

fn seek(driver: &Driver, at_ms: u64) -> Result<()> {
    driver.script(&format!("const input=document.querySelector('#preview-timeline');input.value=String({at_ms});input.dispatchEvent(new Event('change',{{bubbles:true}}));return true;"))?;
    driver.wait(IDLE, 10)
}

fn selected(driver: &Driver) -> Result<Value> {
    driver.script(&format!("{TO_MS_JS}return {{start:toMs(document.querySelector('#timeline-start').value),end:toMs(document.querySelector('#timeline-end').value),selection:document.querySelector('#timeline-selection').value}};"))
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

fn snap_state(driver: &Driver) -> Result<Value> {
    driver.script(SNAP_RENDER_OBSERVATION)
}

const SNAP_RENDER_OBSERVATION: &str = r#"
    const button = document.querySelector('#timeline-snap'), editor = document.querySelector('#ocr-timeline-editor');
    const preview = document.querySelector('.preview-shell');
    const observation = {
        sampled_at: new Date().toISOString(), sampled_at_ms: performance.now(),
        missing: !button || !editor || !preview, settled: false
    };
    if (observation.missing) return observation;
    const probe = document.createElement('span');
    probe.setAttribute('aria-hidden', 'true');
    probe.style.cssText = 'position:fixed!important;visibility:hidden!important;pointer-events:none!important;width:0!important;height:0!important;overflow:hidden!important;transition:none!important;animation:none!important;color:var(--text)!important;background-color:var(--surface-alt)!important;';
    try {
        button.parentElement.appendChild(probe);
        const style = getComputedStyle(button), expected = getComputedStyle(probe);
        const animations = typeof button.getAnimations === 'function' ? button.getAnimations() : [];
        Object.assign(observation, {
            aria_pressed: button.getAttribute('aria-pressed'), disabled: button.disabled,
            background: style.backgroundColor, color: style.color, opacity: style.opacity,
            expected_background: expected.backgroundColor, expected_color: expected.color,
            preview_busy: preview.getAttribute('aria-busy'), timeline_dragging: editor.classList.contains('dragging'),
            transition_property: style.transitionProperty, transition_duration: style.transitionDuration,
            transition_delay: style.transitionDelay, animations_supported: typeof button.getAnimations === 'function',
            animation_count: animations.length, animations: animations.slice(0, 8).map(animation => ({
                transition_property: String(animation.transitionProperty ?? '').slice(0, 80),
                play_state: animation.playState, pending: animation.pending,
                current_time_ms: typeof animation.currentTime === 'number' ? animation.currentTime : null
            }))
        });
        observation.settled = observation.aria_pressed === 'false' && observation.disabled === false &&
            observation.preview_busy === 'false' && observation.timeline_dragging === false &&
            observation.background === observation.expected_background &&
            observation.color === observation.expected_color && observation.opacity === '1';
    } finally {
        probe.remove();
    }
    return observation;
"#;

fn settle_snap(driver: &Driver, output: &Path) -> Result<Value> {
    let started = std::time::Instant::now();
    let immediate = snap_state(driver)?;
    // Enabled/pressed attributes precede the button's natural color and opacity transitions.
    let settled = driver.wait(
        &format!(
            "const observation=(()=>{{{SNAP_RENDER_OBSERVATION}}})();return observation.settled===true;"
        ),
        3,
    );
    let final_state = snap_state(driver);
    let observation = json!({
        "schema":1,"source_sha":std::env::var("GITHUB_SHA")?,"target":std::env::var("NVSF_TARGET_ID")?,
        "immediate":immediate,"final":match &final_state {
            Ok(value)=>value.clone(),Err(error)=>json!({"error":error.to_string()})
        },
        "settle_wait_succeeded":settled.is_ok(),"settle_limit_seconds":3,
        "elapsed_ms":started.elapsed().as_millis(),
        "passed":settled.is_ok()&&final_state.as_ref().is_ok_and(|value|value["settled"]==true)
    });
    // Keep both samples and bounded animation diagnostics even when the wait or final read fails.
    std::fs::write(
        output.join("ocr-timeline-observation.json"),
        serde_json::to_vec_pretty(&observation)?,
    )?;
    settled?;
    final_state?;
    if observation["passed"] != true {
        return Err(format!("Timeline Snap render changed after settling: {observation}").into());
    }
    Ok(observation)
}

fn stage_geometry(driver: &Driver) -> Result<Value> {
    let geometry = driver.script(r#"
        const panel=document.querySelector('.source-panel'),stage=document.querySelector('#extract-video-stage');
        const preview=stage.querySelector('.preview-shell'),transport=panel.querySelector('.transport');
        const rect=element=>{const r=element.getBoundingClientRect();return {left:r.left,top:r.top,right:r.right,bottom:r.bottom,width:r.width,height:r.height};};
        const outer=rect(stage),inner=rect(preview),controls=rect(transport),root=document.documentElement;
        const padding=parseFloat(getComputedStyle(stage).paddingTop);
        const handles=Array.from(stage.querySelectorAll('.stage-resizer-top,.stage-resizer-bottom'),rect);
        const contained=inner.width>0&&inner.height>=159&&inner.left>=outer.left-1&&inner.right<=outer.right+1&&inner.top>=outer.top-1&&inner.bottom<=outer.bottom+1;
        const beforeTransport=outer.bottom<=controls.top+1&&inner.bottom<=controls.top+1;
        const minimum=inner.height+padding+handles.reduce((height,handle)=>height+handle.height,0);
        const noOuterOverflow=root.scrollWidth<=innerWidth+2&&root.scrollHeight<=innerHeight+2;
        return {stage:outer,preview:inner,transport:controls,handles,padding_top:padding,required_height:minimum,
            source_panel:{...rect(panel),client_width:panel.clientWidth,scroll_width:panel.scrollWidth,client_height:panel.clientHeight,scroll_height:panel.scrollHeight,scroll_top:panel.scrollTop},
            inspector_width:document.querySelector('#extract-inspector').getBoundingClientRect().width,
            viewport:{width:innerWidth,height:innerHeight},document:{width:root.scrollWidth,height:root.scrollHeight},
            preview_contained:contained,stage_before_transport:beforeTransport,no_outer_overflow:noOuterOverflow,
            passed:contained&&beforeTransport&&outer.height+1>=minimum&&noOuterOverflow&&panel.scrollWidth<=panel.clientWidth+2};
    "#)?;
    if geometry["passed"] != true {
        return Err(format!(
            "Extract preview escaped its stage or overlapped transport: {geometry}"
        )
        .into());
    }
    Ok(geometry)
}

fn separator_restore_keys(
    state: &Value,
    increase: &'static str,
    decrease: &'static str,
) -> Result<Vec<&'static str>> {
    let value = state["value"]
        .as_i64()
        .ok_or("Missing separator position")?;
    let min = state["min"].as_i64().ok_or("Missing separator minimum")?;
    let max = state["max"].as_i64().ok_or("Missing separator maximum")?;
    if value < min || value > max {
        return Err(format!("Separator position is outside its bounds: {state}").into());
    }
    // Use the real 16px keyboard step from an endpoint that reaches the observed value.
    let (reset, step, count) = if (value - min) % 16 == 0 {
        ("Home", increase, (value - min) / 16)
    } else if (max - value) % 16 == 0 {
        ("End", decrease, (max - value) / 16)
    } else {
        return Err(format!(
            "Cannot restore the observed separator with its keyboard controls: {state}"
        )
        .into());
    };
    let mut keys = vec![reset];
    keys.extend(std::iter::repeat_n(step, count as usize));
    Ok(keys)
}

fn stage_controls(driver: &Driver) -> Result<Value> {
    driver.script("const read=selector=>{const handle=document.querySelector(selector);return {value:Number(handle.getAttribute('aria-valuenow')),min:Number(handle.getAttribute('aria-valuemin')),max:Number(handle.getAttribute('aria-valuemax'))};};return {inspector:read('#inspector-splitter'),top:read('.stage-resizer-top'),scroll:document.querySelector('.source-panel').scrollTop,focus:document.activeElement.id,viewport:{width:innerWidth,height:innerHeight,client_width:document.documentElement.clientWidth}};")
}

fn restore_separator(
    driver: &Driver,
    selector: &str,
    position: i64,
    increase: &'static str,
    decrease: &'static str,
) -> Result<()> {
    // A viewport refresh can change the maximum; restore the observed value against current bounds.
    let state = driver.script(&format!("const handle=document.querySelector({});return {{value:{position},min:Number(handle.getAttribute('aria-valuemin')),max:Number(handle.getAttribute('aria-valuemax'))}};",serde_json::to_string(selector)?))?;
    for value in separator_restore_keys(&state, increase, decrease)? {
        key(driver, selector, value)?;
    }
    Ok(())
}

/// Resize through the real separators, then restore their observed positions and source scroll.
fn verify_stage_layout(driver: &Driver) -> Result<(Value, Value)> {
    let initial = stage_controls(driver)?;
    let inspector_position = initial["inspector"]["value"]
        .as_i64()
        .ok_or("Missing initial inspector position")?;
    let top_position = initial["top"]["value"]
        .as_i64()
        .ok_or("Missing initial stage top position")?;
    let result = (|| -> Result<(Value, Value)> {
        let original = stage_geometry(driver)?;
        // Exercise the viewport listener before its supported separator extremes, without an OS resize.
        driver.script("window.dispatchEvent(new Event('resize'));return true;")?;
        let refreshed = driver.wait("const handle=document.querySelector('#inspector-splitter');return Number(handle.getAttribute('aria-valuemax'))>Number(handle.getAttribute('aria-valuemin'))&&Math.abs(document.querySelector('#extract-inspector').getBoundingClientRect().width-Number(handle.getAttribute('aria-valuenow')))<1;",5);
        let refreshed_controls = stage_controls(driver)?;
        refreshed.map_err(|error| format!("Viewport handler did not expose distinct resize bounds: initial={initial}, refreshed={refreshed_controls}, original={original}; {error}"))?;
        key(driver, "#inspector-splitter", "Home")?;
        driver.wait("const handle=document.querySelector('#inspector-splitter');return handle.getAttribute('aria-valuenow')===handle.getAttribute('aria-valuemin')&&Math.abs(document.querySelector('#extract-inspector').getBoundingClientRect().width-Number(handle.getAttribute('aria-valuenow')))<1;",5)?;
        let wide = stage_geometry(driver)?;
        key(driver, "#inspector-splitter", "End")?;
        driver.wait("const handle=document.querySelector('#inspector-splitter');return handle.getAttribute('aria-valuenow')===handle.getAttribute('aria-valuemax')&&Math.abs(document.querySelector('#extract-inspector').getBoundingClientRect().width-Number(handle.getAttribute('aria-valuenow')))<1;",5)?;
        let narrow = stage_geometry(driver)?;
        if wide["source_panel"]["width"].as_f64().unwrap_or(0.0)
            <= narrow["source_panel"]["width"].as_f64().unwrap_or(f64::MAX) + 16.0
        {
            return Err(format!(
                "Inspector resizing did not exercise distinct source widths: controls={initial}, wide={wide}, narrow={narrow}"
            )
            .into());
        }
        key(driver, ".stage-resizer-top", "End")?;
        driver.wait("const stage=document.querySelector('#extract-video-stage');return document.querySelector('.stage-resizer-top').getAttribute('aria-valuenow')==='160'&&getComputedStyle(stage).paddingTop==='160px';",5)?;
        let padded = stage_geometry(driver)?;
        Ok((
            json!({"original":original,"wide":wide,"narrow":narrow,"padded":padded}),
            json!({"delivery":"one programmatic window resize event through the existing viewport handler; physical OS resizing is not qualified",
                "refreshed_controls":refreshed_controls}),
        ))
    })();
    // Restore both controls even if a geometry assertion failed.
    let top_restored = restore_separator(
        driver,
        ".stage-resizer-top",
        top_position,
        "ArrowDown",
        "ArrowUp",
    );
    let inspector_restored = restore_separator(
        driver,
        "#inspector-splitter",
        inspector_position,
        "ArrowLeft",
        "ArrowRight",
    );
    let restore = (|| -> Result<Value> {
        top_restored?;
        inspector_restored?;
        driver.wait(&format!("return Number(document.querySelector('#inspector-splitter').getAttribute('aria-valuenow'))==={}&&Number(document.querySelector('.stage-resizer-top').getAttribute('aria-valuenow'))==={}&&Math.abs(document.querySelector('#extract-inspector').getBoundingClientRect().width-{})<1&&Math.abs(parseFloat(getComputedStyle(document.querySelector('#extract-video-stage')).paddingTop)-{})<1;",initial["inspector"]["value"],initial["top"]["value"],initial["inspector"]["value"],initial["top"]["value"]),5)?;
        driver.script(&format!("document.getElementById({})?.focus({{preventScroll:true}});document.querySelector('.source-panel').scrollTop={};return true;",initial["focus"],initial["scroll"]))?;
        stage_geometry(driver)
    })();
    let (mut geometry, mut resize) = result?;
    geometry["restored"] = restore?;
    resize["restored_controls"] = stage_controls(driver)?;
    resize["initial_controls"] = initial;
    Ok((geometry, resize))
}

fn screenshot(driver: &Driver, output: &Path) -> Result<Value> {
    driver.script("document.querySelector('#ocr-timeline-editor').scrollIntoView({block:'center'});return true;")?;
    driver.wait(IDLE, 10)?;
    let snap_settle = settle_snap(driver, output)?;
    let snapshot = json!({"geometry":stage_geometry(driver)?,"snap":snap_settle["final"],"snap_settle":snap_settle});
    let screenshot = driver.request(reqwest::Method::GET, "/screenshot", json!({}))?;
    std::fs::write(
        output.join("ocr-timeline.png"),
        super::gui::decode_base64(screenshot.as_str().ok_or("Missing timeline screenshot")?)?,
    )?;
    Ok(snapshot)
}

fn source_timing(driver: &Driver) -> Result<Value> {
    driver.script(r#"
        const image=document.querySelector('.source-frame'),position=document.querySelector('#preview-timeline');
        const end=document.querySelector('#range-end').value;
        return {
            source:{name:document.querySelector('.ocr-source-clip > span').textContent,
                width:image.naturalWidth,height:image.naturalHeight,duration_ms:Number(position.max)+1},
            timeline:{count:document.querySelectorAll('.ocr-timeline-segment').length,
                inverted:document.querySelectorAll('.ocr-timeline-segment.inverted').length,
                skipped:document.querySelectorAll('.ocr-timeline-segment.skipped').length,
                selected_start:document.querySelector('#timeline-start').value,
                selected_end:document.querySelector('#timeline-end').value,
                selected_enabled:document.querySelector('#timeline-enabled').checked},
            range:{start_ms:(()=>{const s=String(document.querySelector('#range-start').value||'').trim();if(/^\d+$/.test(s))return Number(s);const m=s.match(/^(\d+):(\d+):(\d+)(?:\.(\d+))?$/);return m?((+m[1]*3600+ +m[2]*60+ +m[3])*1000+Number((m[4]||'0').padEnd(3,'0').slice(0,3))):NaN;})(),end_ms:end===''?null:(()=>{const s=String(end).trim();if(/^\d+$/.test(s))return Number(s);const m=s.match(/^(\d+):(\d+):(\d+)(?:\.(\d+))?$/);return m?((+m[1]*3600+ +m[2]*60+ +m[3])*1000+Number((m[4]||'0').padEnd(3,'0').slice(0,3))):NaN;})()},
            position_ms:Number(position.value),preview_inverted:document.querySelector('.frame.editable').getAttribute('data-ocr-inverted')==='true',
            save_label:document.querySelector('#header-save').getAttribute('aria-label'),
            undo_disabled:document.querySelector('#header-undo').disabled,redo_disabled:document.querySelector('#header-redo').disabled,
            settings:{language:document.querySelector('#language')?.dataset.value||'',device:document.querySelector('#device').value,
                quality:document.querySelector('#quality').value,
                regions:Array.from(document.querySelectorAll('.region-row input.region-coords')).map(input=>({label:input.getAttribute('aria-label'),value:input.value}))}
        };
    "#)
}

/// Exercise raw-source admission after a native fixture grant; the OS picker is not involved.
pub fn verify_raw_source_reset(driver: &Driver, output: &Path) -> Result<Value> {
    driver.wait(IDLE, 10)?;
    let initial = source_timing(driver)?;
    if initial["source"]["name"] != "en.mp4"
        || initial["source"]["width"] != 640
        || initial["source"]["height"] != 360
        || initial["source"]["duration_ms"] != 6000
        || initial["timeline"]["count"] != 0
    {
        return Err(format!(
            "Raw-source timing witness needs the clean English fixture: {initial}"
        )
        .into());
    }
    driver.click("#timeline-add")?;
    driver.wait("return document.querySelectorAll('.ocr-timeline-segment').length===1&&document.querySelector('#timeline-enabled')?.checked===true;",5)?;
    for (selector, value) in [
        ("#timeline-start", "2000"),
        ("#timeline-end", "5000"),
        ("#range-start", "2000"),
        ("#range-end", "5000"),
    ] {
        driver.script(&format!(
            "const e=document.querySelector({});e.value={};e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));return e.value;",
            serde_json::to_string(selector)?,
            serde_json::to_string(value)?,
        ))?;
    }
    driver.click("#timeline-invert")?;
    seek(driver, 3000)?;
    driver.wait("return document.querySelector('#timeline-start').value==='00:00:02.000'&&document.querySelector('#timeline-end').value==='00:00:05.000'&&document.querySelector('#range-start').value==='00:00:02.000'&&document.querySelector('#range-end').value==='00:00:05.000'&&document.querySelector('#timeline-enabled').checked&&document.querySelector('#timeline-invert').checked&&document.querySelector('.frame.editable').getAttribute('data-ocr-inverted')==='true'&&document.querySelector('#header-save').getAttribute('aria-label')==='Save unsaved changes';",5)?;
    let before = source_timing(driver)?;
    if before["settings"] != initial["settings"]
        || before["settings"]["regions"]
            .as_array()
            .is_none_or(Vec::is_empty)
    {
        return Err(format!(
            "Timeline authoring changed reusable OCR settings: {initial} -> {before}"
        )
        .into());
    }

    // Keep this native fixture grant out of layout measurements; source admission is real.
    driver.script("const button=document.querySelector('[data-testid=e2e-load-raw-contrast]');if(!button||button.disabled)throw new Error('Raw-source fixture admission unavailable');button.click();return true;")?;
    driver.wait("const image=document.querySelector('.source-frame');return image?.complete&&image.naturalWidth===320&&image.naturalHeight===240&&document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false'&&document.querySelector('[data-testid=e2e-load-raw-contrast]')?.disabled===false&&document.querySelectorAll('.ocr-timeline-segment').length===0&&document.querySelector('#range-start').value==='00:00:00.000'&&document.querySelector('#range-end').value===''&&document.querySelector('#preview-timeline').value==='0'&&document.querySelector('.frame.editable').getAttribute('data-ocr-inverted')==='false'&&document.querySelector('#header-save').getAttribute('aria-label')==='Save'&&document.querySelector('#header-undo').disabled&&document.querySelector('#header-redo').disabled;",15)?;
    let after = source_timing(driver)?;
    if after["source"]["name"] != "source-a.mp4"
        || after["source"]["duration_ms"] != 1000
        || after["settings"] != before["settings"]
    {
        return Err(format!("Raw-source admission changed reusable OCR settings or loaded the wrong video: {before} -> {after}").into());
    }
    let receipt = json!({
        "source_sha":std::env::var("GITHUB_SHA")?,"target":std::env::var("NVSF_TARGET_ID")?,
        "delivery":"programmatic DOM edits and e2e-only native fixture grant followed by production Ui::admit_source",
        "before":before,"after":after,"passed":true,
        "project_save_performed":false,"picker_dirty_guard_exercised":false,
        "native_picker_or_physical_drag_qualified":false
    });
    std::fs::write(
        output.join("source-timeline-reset.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    Ok(receipt)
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
    driver.wait(r#"
        const cap=document.querySelector('.tl-playhead .tl-cti-cap'),line=document.querySelector('.tl-playhead .tl-cti-line'),clock=document.querySelector('.tl-timecode');
        return [cap,line,clock].every(e=>e?.getClientRects().length)&&/\d+:\d{2}/.test(clock.value || clock.textContent);
    "#, 5)?;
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
    driver.wait(IDLE, 10)?;
    driver.wait("const snap=document.querySelector('#timeline-snap');return snap?.disabled===false&&snap.getAttribute('aria-pressed')==='true';",5)?;
    driver.click("#timeline-snap")?;
    driver.wait(
        "return document.querySelector('#timeline-snap').getAttribute('aria-pressed')==='false';",
        5,
    )?;
    let snap = snap_state(driver)?;
    let before_trim = selected(driver)?;
    let trimmed_drag = drag(
        driver,
        ".ocr-timeline-clip .ocr-trim-handle.end",
        -0.1,
        false,
    )?;
    driver.wait(&format!("{TO_MS_JS}return toMs(document.querySelector('#timeline-end').value)<{}&&!document.querySelector('#ocr-timeline-editor').classList.contains('dragging');", before_trim["end"]), 5)?;
    let trimmed = selected(driver)?;
    if trimmed["start"] != 0 || trimmed["end"].as_u64().unwrap_or(0) < 1000 {
        return Err(format!("Trim did not preserve a positive source interval: {trimmed}").into());
    }
    driver.click("#header-undo")?;
    driver.wait(
        &format!(
            "{TO_MS_JS}return toMs(document.querySelector('#timeline-end').value)==={};",
            before_trim["end"]
        ),
        5,
    )?;
    driver.click("#header-redo")?;
    driver.wait(
        &format!(
            "{TO_MS_JS}return toMs(document.querySelector('#timeline-end').value)==={};",
            trimmed["end"]
        ),
        5,
    )?;
    let moved_drag = drag(driver, ".ocr-timeline-segment", 0.05, false)?;
    driver.wait(&format!("{TO_MS_JS}return toMs(document.querySelector('#timeline-start').value)>0&&!document.querySelector('#ocr-timeline-editor').classList.contains('dragging');"),5)?;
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
    driver.script("const input=document.querySelector('#timeline-zoom');input.value='500';input.dispatchEvent(new Event('input',{bubbles:true}));return true;")?;
    driver.wait("const fit=document.querySelector('#timeline-fit')?.textContent??'';return document.querySelector('#timeline-zoom').value==='500'&&!fit.startsWith('1.00×');",5)?;
    let zoom = driver.script("return {fit:document.querySelector('#timeline-fit')?.textContent??'',outerWidth:document.documentElement.scrollWidth,viewport:innerWidth};")?;
    if zoom["outerWidth"].as_f64().unwrap_or(f64::MAX)
        > zoom["viewport"].as_f64().unwrap_or(0.0) + 2.0
    {
        return Err(
            format!("Timeline zoom did not stay in its own scroll viewport: {zoom}").into(),
        );
    }
    driver.click("#timeline-fit")?;
    driver.wait("return document.querySelector('#timeline-zoom').value==='0'&&document.querySelector('#timeline-scroll').scrollLeft===0;",5)?;
    driver.wait(IDLE, 10)?;
    let (stage_layout, stage_resize) = verify_stage_layout(driver)?;
    let screenshot = screenshot(driver, output)?;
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
        driver.wait(&format!("{TO_MS_JS}return toMs(document.querySelector('#timeline-start').value)==={start}&&toMs(document.querySelector('#timeline-end').value)==={end};"),5)?;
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
    driver.wait("return document.querySelector('#timeline-start').value==='00:00:03.000'&&!!document.querySelector('[role=alert]')?.textContent;",5)?;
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
            "schema":1,"source_sha":std::env::var("GITHUB_SHA")?,"target":std::env::var("NVSF_TARGET_ID")?,
            "delivery":"programmatic DOM activation and mouse/keyboard events on real Next.js controls",
            "ruler":ruler,"split_at_ms":split_at,"trim":{"gesture":trimmed_drag,"before":before_trim,"after":trimmed},
            "move":{"gesture":moved_drag,"after":moved},"cancel":cancelled_drag,"selection_key":selection_key,
            "zoom":zoom,"home":home,"disjoint_marks":marks,"snap_after_click":snap,
            "stage_layout":stage_layout,"stage_resize":stage_resize,"screenshot":screenshot,
            "add":true,"invert_preview":true,"split":true,"razor":true,"disable":true,"undo_redo":true,
            "rejected_overlap_restores_input":true,"clean_reset":true,"native_picker_or_physical_drag_qualified":false
        }))?,
    )?;
    Ok(())
}
