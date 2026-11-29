use super::gui::{Driver, Result, close_probe};
use serde_json::{Value, json};
use std::path::Path;

const OBSERVATION: &str = r#"
    const ids=['about-modal','shortcuts-modal','close-modal'];
    const rect=element=>{
        const box=element.getBoundingClientRect();
        return {left:box.left,top:box.top,right:box.right,bottom:box.bottom,width:box.width,height:box.height};
    };
    const box=element=>({tag:element.tagName,rect:rect(element),
        scroll_top:element.scrollTop,scroll_left:element.scrollLeft,
        scroll_height:element.scrollHeight,scroll_width:element.scrollWidth,
        client_height:element.clientHeight,client_width:element.clientWidth});
    const observe=()=>{
        const root=document.scrollingElement,body=document.body,html=document.documentElement;
        if(!root||!body)throw new Error('Missing document scrolling geometry');
        const dialogs=ids.map(id=>{
            const element=document.getElementById(id);
            if(!element)throw new Error('Missing dialog '+id);
            const style=getComputedStyle(element),bounds=rect(element);
            const rendered=style.display!=='none'&&bounds.width>0&&bounds.height>0;
            return {id,open:element.open,modal:element.matches(':modal'),display:style.display,
                position:style.position,insets:[style.top,style.right,style.bottom,style.left],
                overlay:style.getPropertyValue('overlay'),translate:style.translate,opacity:style.opacity,
                rendered,rect:bounds,scroll_height:element.scrollHeight,client_height:element.clientHeight,
                contained:!rendered||(bounds.left>=-1&&bounds.top>=-1&&bounds.right<=innerWidth+1&&bounds.bottom<=innerHeight+1),
                centered:rendered&&Math.abs((bounds.left+bounds.right)/2-innerWidth/2)<=1&&Math.abs((bounds.top+bounds.bottom)/2-innerHeight/2)<=1};
        });
        const active=document.activeElement,shell=document.querySelector('.shell');
        const closedFocus=active?.closest('dialog:not([open])')?.id??null;
        const noOverflow=root.scrollWidth<=innerWidth+2&&root.scrollHeight<=innerHeight+2
            &&html.scrollWidth<=innerWidth+2&&html.scrollHeight<=innerHeight+2
            &&body.scrollWidth<=body.clientWidth+2&&body.scrollHeight<=body.clientHeight+2;
        const atOrigin=scrollX===0&&scrollY===0&&root.scrollTop===0&&root.scrollLeft===0&&body.scrollTop===0&&body.scrollLeft===0;
        const closeLock=!!window.__NVSF_CLOSE_LOCK__,shellInert=shell?.inert===true,bodyInert=body.inert;
        const ready=window.__NVSF_CLOSE_READY__===true;
        const openEnabled=document.querySelector('#header-open-video')?.disabled===false;
        return {at_ms:performance.now(),viewport:{width:innerWidth,height:innerHeight},page:{left:scrollX,top:scrollY},
            scrolling_element:box(root),html:box(html),body:box(body),dialogs,
            active:{id:active?.id??null,tag:active?.tagName??null,connected:active?.isConnected===true,closed_dialog:closedFocus},
            document_focused:document.hasFocus(),visibility:document.visibilityState,
            close_lock:closeLock,shell_inert:shellInert,body_inert:bodyInert,native_close_ready:ready,open_video_enabled:openEnabled,
            no_document_overflow:noOverflow,root_at_origin:atOrigin,
            geometry_passed:noOverflow&&atOrigin&&dialogs.every(dialog=>dialog.position==='fixed'&&dialog.contained),
            unlocked:!closeLock&&!shellInert&&!bodyInert&&openEnabled,
            all_closed:dialogs.every(dialog=>!dialog.open&&dialog.display==='none'),
            no_closed_focus:closedFocus===null,
            supports:{overlay:CSS.supports('overlay','auto'),discrete:CSS.supports('transition-behavior','allow-discrete'),reduced_motion:matchMedia('(prefers-reduced-motion: reduce)').matches}};
    };
"#;

fn observation(driver: &Driver) -> Result<Value> {
    driver.script(&format!("{OBSERVATION}\nreturn observe();"))
}

fn settle_open(driver: &Driver, id: &str) -> Result<Value> {
    driver.wait(
        &format!(
            "{OBSERVATION}\nconst sample=observe(),dialog=sample.dialogs.find(dialog=>dialog.id==={});return sample.geometry_passed&&dialog.open&&dialog.modal&&dialog.opacity==='1'&&dialog.centered;",
            serde_json::to_string(id)?
        ),
        3,
    )?;
    observation(driver)
}

/// Observe real close handlers without correcting scrolling or changing transition styles.
fn close_episode(driver: &Driver, id: &str, selector: &str) -> Result<Value> {
    let script = format!(
        "{OBSERVATION}\n{}",
        r#"
        const id=arguments[0],selector=arguments[1],done=arguments[arguments.length-1];
        const dialog=document.getElementById(id),button=document.querySelector(selector);
        if(!dialog?.open||!button||button.disabled||!dialog.contains(button))throw new Error('Real dialog close control is unavailable');
        const started=performance.now(),observations=[];
        let finished=false,frame=null,timer=null,observer=null,framesChecked=0,stable=0,last=null;
        const finish=(passed,reason)=>{
            if(finished)return;finished=true;
            clearTimeout(timer);if(frame!==null)cancelAnimationFrame(frame);observer?.disconnect();
            done({passed,reason,close_selector:selector,limit_ms:3000,min_observe_ms:200,
                frames_checked:framesChecked,stable_frames:stable,elapsed_ms:performance.now()-started,observations,final:last});
        };
        const sample=stage=>{
            const current={...observe(),stage};last=current;
            if(observations.length<32)observations.push(current);else observations[31]=current;
            if(!current.geometry_passed)finish(false,'Modal exit escaped the viewport or moved the document');
            return current;
        };
        const tick=()=>{
            if(finished)return;
            try{
                framesChecked++;
                const current=sample('animation-frame');if(finished)return;
                const closed=current.dialogs.find(entry=>entry.id===id);
                stable=!closed.open&&closed.display==='none'&&current.all_closed&&current.unlocked&&current.no_closed_focus?stable+1:0;
                if(stable>=3&&performance.now()-started>=200){finish(true,'Every observed exit frame stayed contained and unlocked');return;}
                frame=requestAnimationFrame(tick);
            }catch(error){finish(false,String(error));}
        };
        observer=new MutationObserver(()=>{if(!finished){try{sample('open-attribute-change');}catch(error){finish(false,String(error));}}});
        observer.observe(dialog,{attributes:true,attributeFilter:['open']});
        timer=setTimeout(()=>{
            if(finished)return;
            try{sample('deadline');}catch(error){finish(false,String(error));return;}
            finish(false,'Modal did not finish its exit and unlock within 3s');
        },3000);
        try{
            sample('before-click');if(finished)return;
            button.click();sample('after-click');if(finished)return;
            queueMicrotask(()=>{if(!finished){try{sample('after-microtask');}catch(error){finish(false,String(error));}}});
            frame=requestAnimationFrame(tick);
        }catch(error){finish(false,String(error));}
        "#
    );
    driver.request(
        reqwest::Method::POST,
        "/execute/async",
        json!({"script":script,"args":[id,selector]}),
    )
}

fn open(driver: &Driver, id: &str, case: &mut Value) -> Result<()> {
    match id {
        "about-modal" => {
            driver.click("#menu-trigger-help")?;
            // Preserve the menu's focus-before-click order when dispatching its real action.
            driver.script("const button=document.querySelector('#menu-item-help-1');if(!button||button.disabled||!button.getClientRects().length)throw new Error('About command is unavailable');button.focus();button.click();return true;")?;
        }
        "shortcuts-modal" => driver.click("#header-shortcuts")?,
        "close-modal" => {
            let probe = close_probe(driver)?;
            case["close_probe_before"] = probe.clone();
            if (probe["dirty"] != true && probe["draft"] != true) || probe["busy"] != false {
                return Err("Native close-cancel witness requires proven unsaved state; close was not requested".into());
            }
            driver.wait("return window.__NVSF_CLOSE_READY__===true&&!window.__NVSF_CLOSE_LOCK__&&!document.querySelector('.shell').inert&&!document.body.inert&&document.querySelector('#header-open-video')?.disabled===false;", 3)?;
            let requested = driver.request(reqwest::Method::POST,"/execute/async",json!({
                "script":"const done=arguments[arguments.length-1];window.__TAURI__.core.invoke('e2e_request_close').then(()=>done({requested:true}),error=>done({error:String(error)}));","args":[]
            }))?;
            case["native_request"] = requested.clone();
            if requested["requested"] != true {
                return Err(
                    "Native close request was not delivered; inspect modal-geometry.json".into(),
                );
            }
        }
        _ => return Err("Unknown modal geometry case".into()),
    }
    Ok(())
}

fn verify_case(driver: &Driver, id: &str, case: &mut Value) -> Result<()> {
    let before = observation(driver)?;
    case["before"] = before.clone();
    if before["geometry_passed"] != true
        || before["all_closed"] != true
        || before["unlocked"] != true
        || before["no_closed_focus"] != true
    {
        return Err("Modal geometry case requires a contained, closed, unlocked baseline".into());
    }
    let workspace = crate::gui_studio::modal_workspace(driver)?;
    case["workspace_before"] = workspace.clone();
    open(driver, id, case)?;
    let opened = settle_open(driver, id)?;
    case["opened"] = opened;
    let selector = match id {
        "about-modal" => "#about-modal .dialog-actions button",
        "shortcuts-modal" => "#shortcuts-modal .dialog-actions button",
        "close-modal" => "#close-cancel",
        _ => return Err("Unknown modal close control".into()),
    };
    let closed = close_episode(driver, id, selector)?;
    case["close"] = closed.clone();
    if closed["passed"] != true {
        return Err(format!(
            "Modal exit geometry failed for {id}: {}; inspect modal-geometry.json",
            closed["reason"]
        )
        .into());
    }
    if id == "close-modal" {
        let probe = close_probe(driver)?;
        case["close_probe_after"] = probe.clone();
        if probe != case["close_probe_before"] {
            return Err("Cancelling native close changed the protected workspace state".into());
        }
    }
    let after = observation(driver)?;
    case["after"] = after.clone();
    let restored = crate::gui_studio::modal_workspace(driver)?;
    case["workspace_after"] = restored.clone();
    if after["geometry_passed"] != true
        || after["all_closed"] != true
        || after["unlocked"] != true
        || after["no_closed_focus"] != true
        || restored != workspace
    {
        return Err("Modal exit did not restore the same unlocked workspace".into());
    }
    case["passed"] = json!(true);
    Ok(())
}

pub(super) fn verify(driver: &Driver, output: &Path) -> Result<()> {
    let mut receipt = json!({
        "schema":1,"source_sha":std::env::var("GITHUB_SHA")?,"target":std::env::var("NVSF_TARGET_ID")?,"passed":false,
        "method":"Actual About and Shortcuts commands, then guarded native close request and Cancel; real handlers, immediate/mutation/animation-frame observations without scroll or CSS corrections",
        "baseline":null,"cases":[]
    });
    let result = (|| -> Result<()> {
        driver.wait("return document.querySelector('.preview-shell')?.getAttribute('aria-busy')==='false'&&document.querySelector('#header-open-video')?.disabled===false;", 5)?;
        let initial = observation(driver)?;
        receipt["baseline"] = json!({
            "workspace":crate::gui_studio::modal_workspace(driver)?,
            "closed_dialogs":initial["dialogs"],"geometry":initial
        });
        if initial["geometry_passed"] != true
            || initial["all_closed"] != true
            || initial["unlocked"] != true
            || initial["no_closed_focus"] != true
        {
            return Err("Closed modal positioning must stay fixed and contained before activation; inspect modal-geometry.json".into());
        }
        for id in ["about-modal", "shortcuts-modal", "close-modal"] {
            let mut case = json!({"dialog":id,"passed":false});
            let verified = verify_case(driver, id, &mut case);
            receipt["cases"]
                .as_array_mut()
                .ok_or("Missing modal geometry cases")?
                .push(case);
            verified?;
        }
        receipt["passed"] = json!(true);
        Ok(())
    })();
    if let Err(error) = &result {
        receipt["error"] = json!(error.to_string());
        receipt["failure"] =
            observation(driver).unwrap_or_else(|error| json!({"error":error.to_string()}));
        // Recovery may only cancel open dialogs; it never accepts save/discard or changes their properties.
        let recovery = driver.script("for(const selector of ['#close-modal[open] #close-cancel','#shortcuts-modal[open] .dialog-actions button','#about-modal[open] .dialog-actions button'])document.querySelector(selector)?.click();return true;");
        receipt["recovery_requested"] = json!(recovery.is_ok());
    }
    std::fs::write(
        output.join("modal-geometry.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    result
}
