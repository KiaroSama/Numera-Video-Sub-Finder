use super::gui::{Driver, Result};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub fn verify(driver: &Driver, output: &Path) -> Result<()> {
    let original = driver.script(
        r#"
        const select = document.querySelector('#language'), input = document.querySelector('#language-search');
        if(!select||!input||window.__nvsfLanguageFocusAudit)
            throw new Error('Language focus witness could not acquire its original input');
        window.__nvsfLanguageFocusAudit={input,phase:'initial',mouse:[]};
        return {language: select.value, options: select.options.length};
        "#,
    )?;
    let result = (|| -> Result<Value> {
        let mut receipts = Vec::new();
        driver.select("#language", "fa")?;
        query(driver, "chinese vertical")?;
        let query_state = state(driver)?;
        assert_selection(&query_state, "fa", &original)?;
        if query_state["role"] != "combobox"
            || query_state["autocomplete"] != "list"
            || query_state["expanded"] != "true"
            || query_state["controlledRole"] != "listbox"
            || query_state["matches"].as_array().map(Vec::len) != Some(2)
            || query_state["matches"].as_array().is_none_or(|options| {
                options.iter().any(|option| option["tabIndex"] != -1)
                    || options
                        .iter()
                        .filter(|option| option["selected"] == "true")
                        .count()
                        != 1
            })
            || query_state["activeSelected"] != "true"
            || query_state["focused"] != true
        {
            return Err(format!("Language search semantics failed: {query_state}").into());
        }
        receipts.push(checkpoint(driver, "filtered-query", "fa")?);

        query(driver, "a")?;
        let (scrolled, after_scroll) = verify_scroll(driver, output, &original)?;

        query(driver, "zzzz-no-language")?;
        key(driver, "Enter", false)?;
        let no_match = state(driver)?;
        assert_selection(&no_match, "fa", &original)?;
        if no_match["query"] != "zzzz-no-language"
            || no_match["active"].as_str().is_some_and(|id| !id.is_empty())
            || no_match["matches"].as_array().map(Vec::len) != Some(0)
            || no_match["emptyStatus"] != true
        {
            return Err(format!("Unmatched language search changed selection: {no_match}").into());
        }
        receipts.push(checkpoint(driver, "no-match", "fa")?);
        driver.script("window.__nvsfLanguageFocusAudit.phase='clear-after-blur';document.querySelector('#device').focus();return true;")?;
        let before_clear = state(driver)?;
        if before_clear["activeId"] != "device"
            || before_clear["focused"] != false
            || before_clear["query"] != "zzzz-no-language"
            || before_clear["expanded"] != "false"
        {
            return Err(format!(
                "Clear-button setup did not retain the blurred query: {before_clear}"
            )
            .into());
        }
        let clear_mouse = mouse_sequence(
            driver,
            "button[aria-label='Clear language search']",
            "clear-button",
        )?;
        driver.wait(
            "const input=document.querySelector('#language-search');return input?.value === '' && input.getAttribute('aria-expanded')==='false' && document.activeElement===input;",
            5,
        )?;
        let cleared = state(driver)?;
        assert_selection(&cleared, "fa", &original)?;

        query(driver, "japanese")?;
        key(driver, "Enter", true)?;
        let composition = state(driver)?;
        assert_selection(&composition, "fa", &original)?;
        if composition["query"] != "japanese" {
            return Err(format!("Composing Enter committed a language: {composition}").into());
        }
        key(driver, "Escape", false)?;
        query(driver, "chinese vertical")?;
        key(driver, "ArrowDown", false)?;
        let moved = state(driver)?;
        assert_selection(&moved, "fa", &original)?;
        if moved["active"] != moved["matches"][1]["id"]
            || moved["activeSelected"] != "true"
            || moved["focused"] != true
        {
            return Err(format!("ArrowDown did not announce the next option: {moved}").into());
        }
        key(driver, "Escape", false)?;
        let cancelled = state(driver)?;
        assert_selection(&cancelled, "fa", &original)?;
        if cancelled["query"] != "" || cancelled["expanded"] != "false" {
            return Err(format!("Escape did not cancel language search: {cancelled}").into());
        }

        query(driver, "chinese vertical")?;
        key(driver, "ArrowDown", false)?;
        key(driver, "Enter", false)?;
        driver.wait("const input=document.querySelector('#language-search');return document.querySelector('#language')?.value === 'chi_tra_vert' && input?.value === '' && input.getAttribute('aria-expanded')==='false' && document.activeElement===input;", 5)?;
        let committed = state(driver)?;
        assert_selection(&committed, "chi_tra_vert", &original)?;
        receipts.push(checkpoint(
            driver,
            "explicit-keyboard-choice",
            "chi_tra_vert",
        )?);

        query(driver, "فارسی")?;
        let option_mouse = mouse_sequence(driver, "#language-option-fa", "language-option")?;
        driver.wait("const input=document.querySelector('#language-search');return document.querySelector('#language')?.value === 'fa' && input?.value === '' && input.getAttribute('aria-expanded')==='false' && document.activeElement===input;", 5)?;
        let pointer_choice = state(driver)?;
        assert_selection(&pointer_choice, "fa", &original)?;
        if pointer_choice["focused"] != true {
            return Err(
                format!("Pointer choice did not return focus to search: {pointer_choice}").into(),
            );
        }
        query(driver, "japanese")?;
        key(driver, "Tab", false)?;
        let tab = state(driver)?;
        assert_selection(&tab, "fa", &original)?;
        if tab["expanded"] != "false" || tab["query"] != "japanese" {
            return Err(format!("Tab did not close search without committing: {tab}").into());
        }
        query(driver, "japanese")?;
        driver.script("window.__nvsfLanguageFocusAudit.phase='ordinary-blur';document.querySelector('#device').focus();return true;")?;
        let blurred = state(driver)?;
        assert_selection(&blurred, "fa", &original)?;
        if blurred["focused"] != false
            || blurred["activeId"] != "device"
            || blurred["expanded"] != "false"
            || blurred["query"] != "japanese"
        {
            return Err(format!(
                "Ordinary blur stole focus or lost the uncommitted query: {blurred}"
            )
            .into());
        }
        driver.select(
            "#language",
            original["language"]
                .as_str()
                .ok_or("Missing original language")?,
        )?;
        driver.script("window.__nvsfLanguageFocusAudit.phase='navigation-away';return true;")?;
        driver.click("nav[aria-label='Workspace navigation'] .nav-item:nth-of-type(2)")?;
        driver.click("[data-testid=queue-refresh]")?;
        driver.wait("return document.querySelector('h1')?.textContent==='Queue' && document.querySelector('[data-testid=queue-refresh]')?.disabled === false && document.querySelectorAll('.queue-row').length === 0;", 5)?;
        let navigation_away = state(driver)?;
        if navigation_away["focused"] != false
            || navigation_away["stableInput"] != true
            || navigation_away["inputVisible"] != false
        {
            return Err(format!(
                "Navigation focused or replaced the hidden language input: {navigation_away}"
            )
            .into());
        }
        driver.script("window.__nvsfLanguageFocusAudit.phase='navigation-return';return true;")?;
        driver.click("nav[aria-label='Workspace navigation'] .nav-item:nth-of-type(1)")?;
        driver.wait("return document.querySelector('h1')?.textContent==='Extract' && document.querySelector('.source-frame')?.naturalWidth > 0 && document.querySelector('#extract-start')?.disabled === false;", 10)?;
        let navigation_return = state(driver)?;
        if navigation_return["focused"] != false
            || navigation_return["stableInput"] != true
            || navigation_return["inputVisible"] != true
            || navigation_return["expanded"] != "false"
        {
            return Err(format!(
                "Returning to Extract stole focus or reopened the popup: {navigation_return}"
            )
            .into());
        }
        Ok(json!({
            "query": query_state, "no_match": no_match, "cleared": cleared,
            "before_clear": before_clear, "clear_mouse": clear_mouse, "option_mouse": option_mouse,
            "listbox_scroll": scrolled, "scroll_bounds": after_scroll,
            "composition_event": composition, "navigation": moved, "cancelled": cancelled,
            "committed": committed, "pointer_choice": pointer_choice, "tab": tab,
            "ordinary_blur": blurred, "navigation_away": navigation_away, "navigation_return": navigation_return,
            "native_queue_receipts": receipts,
            "mouse_method": "programmatic cancelable mousedown, conditional default focus, mouseup and click",
            "physical_pointer_verified": false, "physical_ime_and_native_tab_traversal_verified": false
        }))
    })();
    let diagnostic = result
        .as_ref()
        .err()
        .map(|_| state(driver).unwrap_or_else(|error| json!({"snapshot_error":error.to_string()})));
    let cleanup = driver.script("delete window.__nvsfLanguageFocusAudit;return true;");
    let receipt = result.map_err(|error| {
        format!(
            "Language witness failed: {error}; diagnostic={}",
            diagnostic.unwrap_or(Value::Null)
        )
    })?;
    cleanup?;
    std::fs::write(
        output.join("language-selection.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    Ok(())
}

const SCROLL_OBSERVATION: &str = r#"
    const rect=element=>{
        const value=element.getBoundingClientRect();
        return {left:value.left,top:value.top,right:value.right,bottom:value.bottom,width:value.width,height:value.height};
    };
    const metrics=element=>{
        const style=getComputedStyle(element);
        return {tag:element.tagName,id:element.id,classes:element.className,rect:rect(element),
            scroll_top:element.scrollTop,scroll_left:element.scrollLeft,
            scroll_height:element.scrollHeight,scroll_width:element.scrollWidth,
            client_top:element.clientTop,client_left:element.clientLeft,
            client_height:element.clientHeight,client_width:element.clientWidth,
            overflow_x:style.overflowX,overflow_y:style.overflowY};
    };
    const observe=()=>{
        const input=document.querySelector('#language-search'),list=document.querySelector('#language-results');
        if(!input||!list||!document.scrollingElement)throw new Error('Language scroll controls are missing');
        const outer=[];
        for(let node=input.parentElement;node;node=node.parentElement)outer.push(metrics(node));
        const visible=element=>{
            const box=rect(element);let left=0,top=0,right=innerWidth,bottom=innerHeight;
            for(const node of outer){
                if(/auto|scroll|hidden|clip/.test(node.overflow_x)){
                    left=Math.max(left,node.rect.left+node.client_left);
                    right=Math.min(right,node.rect.left+node.client_left+node.client_width);
                }
                if(/auto|scroll|hidden|clip/.test(node.overflow_y)){
                    top=Math.max(top,node.rect.top+node.client_top);
                    bottom=Math.min(bottom,node.rect.top+node.client_top+node.client_height);
                }
            }
            return box.width>0&&box.height>0&&box.left>=left-1&&box.right<=right+1&&box.top>=top-1&&box.bottom<=bottom+1;
        };
        const root=metrics(document.scrollingElement),html=metrics(document.documentElement),body=metrics(document.body);
        const active=document.getElementById(input.getAttribute('aria-activedescendant'));
        const other=list.querySelector('[role=option]:not(.active)'),bounds=list.getBoundingClientRect();
        const item=active?.getBoundingClientRect(),top=bounds.top+list.clientTop;
        return {at_ms:performance.now(),viewport:{width:innerWidth,height:innerHeight},page:{left:scrollX,top:scrollY},
            visibility:document.visibilityState,document_focused:document.hasFocus(),scrolling_element:root,html,body,outer,
            no_document_overflow:Math.max(root.scroll_width,html.scroll_width)<=innerWidth+2&&Math.max(root.scroll_height,html.scroll_height)<=innerHeight+2,
            stable_input:input===window.__nvsfLanguageFocusAudit?.input&&input.isConnected,
            focused:document.activeElement===input,input_visible:visible(input),input:rect(input),
            expanded:input.getAttribute('aria-expanded'),list_visible:visible(list),list:metrics(list),
            active:active?.id??null,active_selected:active?.getAttribute('aria-selected')??null,
            active_visible:!!item&&item.top>=top-1&&item.bottom<=top+list.clientHeight+1,
            active_background:active?getComputedStyle(active).backgroundColor:null,
            other_background:other?getComputedStyle(other).backgroundColor:null};
    };
    const close=(left,right)=>Math.abs(left-right)<=0.5;
    const sameRect=(left,right)=>['left','top','right','bottom','width','height'].every(key=>close(left[key],right[key]));
    const sameNode=(left,right)=>left.tag===right.tag&&left.id===right.id&&sameRect(left.rect,right.rect)
        &&['scroll_top','scroll_left','scroll_height','scroll_width','client_height','client_width'].every(key=>left[key]===right[key]);
    const sameOuter=(left,right)=>left.page.left===right.page.left&&left.page.top===right.page.top
        &&left.viewport.width===right.viewport.width&&left.viewport.height===right.viewport.height
        &&sameNode(left.scrolling_element,right.scrolling_element)&&sameNode(left.html,right.html)&&sameNode(left.body,right.body)
        &&left.outer.length===right.outer.length&&left.outer.every((node,index)=>sameNode(node,right.outer[index]));
    const admitted=sample=>sample.no_document_overflow&&sample.stable_input&&sample.focused
        &&sample.document_focused&&sample.visibility==='visible'
        &&sample.input_visible&&sample.list_visible&&sample.expanded==='true'
        &&sample.page.left===0&&sample.page.top===0
        &&sample.scrolling_element.scroll_left===0&&sample.scrolling_element.scroll_top===0;
"#;

/// Settle setup once; subsequent observations never correct focus or scrolling.
fn scroll_frames(
    driver: &Driver,
    baseline: Option<&Value>,
    expected_active: Option<&str>,
) -> Result<Value> {
    let script = format!(
        "{SCROLL_OBSERVATION}\n{}",
        r#"
        const expected=arguments[0],expectedActive=arguments[1],done=arguments[arguments.length-1];
        const before=observe(),observations=[];
        let previous=null,stable=0,finished=false,frame=null,timer=null;
        const finish=(passed,reason)=>{
            if(finished)return;finished=true;clearTimeout(timer);if(frame!==null)cancelAnimationFrame(frame);
            done({passed,reason,before,observations,after:observations.at(-1)??before,
                normalization:expected===null,expected_active:expectedActive,stable_frames:stable,limit_ms:3000});
        };
        if(expected===null){
            if(!before.no_document_overflow){finish(false,'Document overflow before setup normalization');return;}
            const input=document.querySelector('#language-search');
            window.scrollTo({left:0,top:0,behavior:'instant'});
            input.scrollIntoView({block:'nearest',inline:'nearest',behavior:'instant'});
            input.focus({preventScroll:true});
            window.scrollTo({left:0,top:0,behavior:'instant'});
        }else if(!admitted(before)||!sameOuter(expected,before)){
            finish(false,'Keyboard selection immediately changed the settled outer scroll chain');return;
        }
        timer=setTimeout(()=>finish(false,'Language scroll did not settle within3s'),3000);
        const tick=()=>{
            try{
                const current=observe();
                if(observations.length<12)observations.push(current);else observations[11]=current;
                if(expected!==null&&(!admitted(current)||!sameOuter(expected,current))){
                    finish(false,'Keyboard selection changed the settled outer scroll chain');return;
                }
                const unchanged=previous&&sameOuter(previous,current)&&sameRect(previous.input,current.input)&&sameNode(previous.list,current.list);
                const activeReady=expectedActive===null||(current.active===expectedActive&&current.active_selected==='true'&&current.active_visible);
                stable=admitted(current)&&activeReady?(unchanged?stable+1:1):0;previous=current;
                if(stable>=3){finish(true,'Observed three stable animation frames');return;}
                frame=requestAnimationFrame(tick);
            }catch(error){finish(false,String(error));}
        };
        frame=requestAnimationFrame(tick);
        "#
    );
    driver.request(
        reqwest::Method::POST,
        "/execute/async",
        json!({"script":script,"args":[baseline,expected_active]}),
    )
}

fn verify_scroll(driver: &Driver, output: &Path, original: &Value) -> Result<(Value, Value)> {
    let mut receipt = json!({
        "schema":1,"source_sha":std::env::var("GITHUB_SHA")?,"target":std::env::var("NVSF_TARGET_ID")?,
        "passed":false,"method":"Normalize programmatic checkpoint/focus scrolling before the keyboard baseline; observe three stable animation frames and every ArrowDown without further scroll or focus correction",
        "setup":null,"keys":[]
    });
    let result = (|| -> Result<(Value, Value)> {
        let setup = scroll_frames(driver, None, None)?;
        receipt["setup"] = setup.clone();
        if setup["passed"] != true {
            return Err(format!(
                "Language keyboard setup did not settle: {}; inspect language-scroll.json",
                setup["reason"]
            )
            .into());
        }
        let baseline = &setup["after"];
        let initial = state(driver)?;
        assert_selection(&initial, "fa", original)?;
        let options = initial["matches"]
            .as_array()
            .ok_or("Missing initial language matches")?;
        if options.len() < 9
            || initial["active"] != options[0]["id"]
            || baseline["active"] != initial["active"]
        {
            return Err(
                "Language keyboard setup requires nine matches and the first active option".into(),
            );
        }
        receipt["initial_options"] = json!(options);
        for index in 0..8 {
            let expected = options[index + 1]["id"]
                .as_str()
                .ok_or("Missing expected language option identity")?;
            key(driver, "ArrowDown", false)?;
            let observed = scroll_frames(driver, Some(baseline), Some(expected))?;
            receipt["keys"]
                .as_array_mut()
                .ok_or("Missing language scroll observations")?
                .push(json!({"index":index+1,"key":"ArrowDown","observation":observed}));
            if observed["passed"] != true {
                return Err(format!(
                    "Language ArrowDown{} changed an outer container: {}; inspect language-scroll.json",
                    index+1,observed["reason"]
                ).into());
            }
        }
        let scrolled = state(driver)?;
        assert_selection(&scrolled, "fa", original)?;
        let after = driver.request(
            reqwest::Method::POST,
            "/execute/sync",
            json!({"script":format!("{SCROLL_OBSERVATION}\nconst current=observe();return {{...current,admitted:admitted(current),outer_unchanged:sameOuter(arguments[0],current),expected_active:arguments[1],active_expected:current.active===arguments[1]}};"),"args":[baseline,options[8]["id"]]}),
        )?;
        receipt["final"] = after.clone();
        if after["admitted"] != true
            || after["active_expected"] != true
            || after["outer_unchanged"] != true
            || after["active_visible"] != true
            || after["active_selected"] != "true"
            || after["list"]["scroll_top"].as_f64().unwrap_or(0.0) <= 0.0
            || after["active_background"].is_null()
            || after["active_background"] == after["other_background"]
        {
            return Err("Keyboard selection changed outer geometry or did not scroll and highlight the active option; inspect language-scroll.json".into());
        }
        receipt["passed"] = json!(true);
        Ok((
            scrolled,
            json!({
                "page":after["page"]["top"],
                "inspector":after["outer"].as_array().and_then(|nodes|nodes.iter().find(|node|node["id"]=="extract-inspector")).map(|node|&node["scroll_top"]),
                "activeBackground":after["active_background"],"otherBackground":after["other_background"]
            }),
        ))
    })();
    if let Err(error) = &result {
        receipt["error"] = json!(error.to_string());
    }
    std::fs::write(
        output.join("language-scroll.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    result
}

fn mouse_sequence(driver: &Driver, selector: &str, phase: &str) -> Result<Value> {
    // The pinned driver's click endpoint focuses the target after its click handler.
    // Keep the browser's default-focus decision before click, honoring cancellation.
    let receipt = driver.script(&format!(
        r#"
        const audit=window.__nvsfLanguageFocusAudit;
        audit.phase={phase};
        const target=document.querySelector({selector}),input=document.querySelector('#language-search');
        const active=()=>({{id:document.activeElement?.id||null,tag:document.activeElement?.tagName||null}});
        const receipt={{phase:audit.phase,selector:{selector},before:active(),
            targetConnectedBefore:target?.isConnected===true,disabled:target?.matches(':disabled')===true,
            hiddenAncestor:!!target?.closest('[hidden]'),mousedownCancelled:null,defaultFocusApplied:null}};
        audit.mouse.push(receipt);
        if(!receipt.targetConnectedBefore||receipt.disabled||receipt.hiddenAncestor)
            throw new Error('Programmatic mouse target is missing, disconnected, disabled or hidden');
        target.scrollIntoView({{block:'nearest',inline:'nearest'}});
        const rect=target.getBoundingClientRect(),style=getComputedStyle(target);
        receipt.visible=!!target.getClientRects().length&&rect.width>0&&rect.height>0&&style.visibility==='visible'&&style.display!=='none';
        if(!receipt.visible)
            throw new Error('Programmatic mouse target has no visible hit area');
        const options={{bubbles:true,cancelable:true,view:window,button:0,clientX:rect.left+rect.width/2,clientY:rect.top+rect.height/2}};
        const down=new MouseEvent('mousedown',{{...options,buttons:1}});
        const defaultFocus=target.dispatchEvent(down);
        receipt.mousedownCancelled=down.defaultPrevented;receipt.defaultFocusApplied=defaultFocus;
        if(defaultFocus)target.focus();
        receipt.afterDown=active();
        target.dispatchEvent(new MouseEvent('mouseup',{{...options,buttons:0}}));
        target.click();
        Object.assign(receipt,{{afterClick:active(),
            inputConnected:input?.isConnected===true,stableInput:input===audit.input,
            focusedAfterClick:document.activeElement===input,targetConnectedAfterClick:target.isConnected}});
        return receipt;
        "#,
        selector = serde_json::to_string(selector)?,
        phase = serde_json::to_string(phase)?,
    ))?;
    if receipt["mousedownCancelled"] != true
        || receipt["defaultFocusApplied"] != false
        || receipt["inputConnected"] != true
        || receipt["stableInput"] != true
        || receipt["focusedAfterClick"] != true
    {
        return Err(format!("Language mouse sequence violated focus ownership: {receipt}").into());
    }
    Ok(receipt)
}

fn query(driver: &Driver, value: &str) -> Result<()> {
    driver.script(&format!("window.__nvsfLanguageFocusAudit.phase='query';const input=document.querySelector('#language-search');input.focus();input.value={};input.dispatchEvent(new Event('input',{{bubbles:true}}));return true;", serde_json::to_string(value)?))?;
    driver.wait(&format!("return document.querySelector('#language-search')?.value === {} && document.querySelector('#language-search')?.getAttribute('aria-expanded') === 'true';", serde_json::to_string(value)?), 5)
}

fn key(driver: &Driver, value: &str, composing: bool) -> Result<()> {
    driver.script(&format!("window.__nvsfLanguageFocusAudit.phase='keyboard '+{};document.querySelector('#language-search').dispatchEvent(new KeyboardEvent('keydown',{{key:{},isComposing:{composing},bubbles:true,cancelable:true}}));return true;", serde_json::to_string(value)?,serde_json::to_string(value)?))?;
    Ok(())
}

fn state(driver: &Driver) -> Result<Value> {
    driver.script(
        r#"
        const input = document.querySelector('#language-search'), select = document.querySelector('#language');
        const audit = window.__nvsfLanguageFocusAudit, focused = document.activeElement;
        const active = input?.getAttribute('aria-activedescendant');
        const controlled = input && document.getElementById(input.getAttribute('aria-controls'));
        return {
            phase: audit?.phase, activeId: focused?.id || null, activeTag: focused?.tagName || null,
            documentFocused: document.hasFocus(), inputConnected: input?.isConnected === true,
            inputVisible: !!input?.getClientRects().length, route: document.querySelector('h1')?.textContent,
            originalInputConnected: audit?.input?.isConnected === true, stableInput: input === audit?.input,
            mouse: audit?.mouse ?? [],
            query: input?.value, selected: select?.value, options: select?.options.length,
            role: input?.getAttribute('role'), autocomplete: input?.getAttribute('aria-autocomplete'),
            expanded: input?.getAttribute('aria-expanded'), active,
            controlledRole: controlled?.getAttribute('role') ?? null,
            activeSelected: active ? document.getElementById(active)?.getAttribute('aria-selected') : null,
            focused: document.activeElement === input,
            matches: Array.from(document.querySelectorAll('#language-results [role=option]')).map(e => ({id:e.id, selected:e.getAttribute('aria-selected'), tabIndex:e.tabIndex})),
            emptyStatus: Array.from(document.querySelectorAll('.language-picker [role=status]')).some(e => e.textContent.includes('No matching language'))
        };
        "#,
    )
}

fn assert_selection(state: &Value, expected: &str, original: &Value) -> Result<()> {
    if state["selected"] != expected
        || state["options"] != original["options"]
        || state["stableInput"] != true
        || state["inputConnected"] != true
    {
        return Err(
            format!("Committed language or full catalogue changed unexpectedly: {state}").into(),
        );
    }
    Ok(())
}

fn checkpoint(driver: &Driver, phase: &str, expected: &str) -> Result<Value> {
    if queue_entries(driver)?.as_array().map(Vec::len) != Some(0) {
        return Err("Language witness requires an empty isolated fixture queue".into());
    }
    driver.click("#extract-queue")?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let entries = loop {
        let entries = queue_entries(driver)?;
        if entries
            .as_array()
            .is_some_and(|entries| !entries.is_empty())
        {
            break entries;
        }
        let error =
            driver.script("return document.querySelector('[role=alert]')?.textContent || '';")?;
        if error.as_str().is_some_and(|error| !error.is_empty()) {
            return Err(format!("Language queue admission failed: {error}").into());
        }
        if Instant::now() >= deadline {
            return Err(
                format!("Native queue did not receive language selection at {phase}").into(),
            );
        }
        std::thread::park_timeout(Duration::from_millis(50));
    };
    driver.wait(
        "return document.querySelector('#extract-queue')?.disabled === false;",
        5,
    )?;
    if entries.as_array().map(Vec::len) != Some(1) || entries[0]["language"] != expected {
        return Err(format!(
            "Actual native queue received the wrong language at {phase}: {entries}"
        )
        .into());
    }
    let removed = driver.request(
        reqwest::Method::POST,
        "/execute/async",
        json!({"script":"const done=arguments[arguments.length-1];window.__TAURI__.core.invoke('queue_remove',{id:arguments[0]}).then(entries=>done({entries}),error=>done({error:String(error)}));","args":[entries[0]["id"]]}),
    )?;
    if removed["entries"].as_array().map(Vec::len) != Some(0) {
        return Err(format!("Language witness queue cleanup failed: {removed}").into());
    }
    Ok(json!({"phase":phase,"persisted_native_entry":entries[0]}))
}

fn queue_entries(driver: &Driver) -> Result<Value> {
    let result = driver.request(
        reqwest::Method::POST,
        "/execute/async",
        json!({"script":"const done=arguments[arguments.length-1];window.__TAURI__.core.invoke('queue_list').then(entries=>done({entries}),error=>done({error:String(error)}));","args":[]}),
    )?;
    if !result["entries"].is_array() {
        return Err(format!("Could not inspect native language configuration: {result}").into());
    }
    Ok(result["entries"].clone())
}
