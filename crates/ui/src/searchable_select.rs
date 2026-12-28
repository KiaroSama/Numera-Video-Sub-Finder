//! Unified WCAG 2.2 AA searchable combobox popup.
//!
//! Renders a single trigger button that opens a popover with a pinned search
//! input at the top and a filtered scrollable listbox underneath.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectItem {
    pub value: String,
    pub label: String,
    pub meta: String,
    pub search_blob: String,
    pub badge: Option<String>,
}

#[component]
pub(crate) fn SearchableSelect(
    id: &'static str,
    aria_label: &'static str,
    placeholder: &'static str,
    items: Signal<Vec<SelectItem>>,
    selected: Signal<String>,
    on_select: Callback<String>,
    #[prop(optional)] disabled: Signal<bool>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    let active = RwSignal::new(0usize);
    let search_ref = NodeRef::<leptos::html::Input>::new();
    let root_ref = NodeRef::<leptos::html::Div>::new();
    let list_id = format!("{id}-results");
    let search_id = format!("{id}-search");
    let trigger_id = format!("{id}-trigger");

    let close_popup = move || {
        open.set(false);
        query.set(String::new());
    };

    // Close only on real outside pointerdown or focusin so dragging a native
    // scrollbar thumb or clicking scrollbar arrows (where relatedTarget is null)
    // never dismisses the popover or jumps the page.
    let outside_pointer = window_event_listener(leptos::ev::pointerdown, move |e| {
        if !open.get_untracked() {
            return;
        }
        let stays_inside = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
            .zip(root_ref.get_untracked())
            .is_some_and(|(target, root)| root.contains(Some(&target)));
        if !stays_inside {
            close_popup();
        }
    });
    let outside_focus = window_event_listener(leptos::ev::focusin, move |e| {
        if !open.get_untracked() {
            return;
        }
        let Some(target) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        if let Some(root) = root_ref.get_untracked()
            && root.contains(Some(&target))
        {
            return;
        }
        // Ignore non-interactive focus bounces caused by native scrollbar thumbs/arrows.
        if target
            .matches("button, a[href], input, select, textarea, [tabindex]:not([tabindex='-1'])")
            .unwrap_or(false)
        {
            close_popup();
        }
    });
    on_cleanup(move || {
        outside_pointer.remove();
        outside_focus.remove();
    });

    let filtered = Memo::new(move |_| {
        let q = query.get().trim().to_lowercase();
        let all = items.get();
        if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|item| {
                    item.label.to_lowercase().contains(&q)
                        || item.value.to_lowercase().contains(&q)
                        || item.meta.to_lowercase().contains(&q)
                        || item.search_blob.to_lowercase().contains(&q)
                })
                .collect()
        }
    });

    let current_label = move || {
        let val = selected.get();
        items.with(|list| {
            list.iter()
                .find(|item| item.value == val)
                .map(|item| {
                    if item.meta.is_empty() {
                        item.label.clone()
                    } else {
                        format!("{} ({})", item.label, item.meta)
                    }
                })
                .unwrap_or_else(|| {
                    if val.is_empty() {
                        placeholder.to_owned()
                    } else {
                        val
                    }
                })
        })
    };

    let open_popup = move || {
        if disabled.get_untracked() {
            return;
        }
        query.set(String::new());
        let current = selected.get_untracked();
        let idx = items
            .with_untracked(|list| list.iter().position(|i| i.value == current))
            .unwrap_or(0);
        active.set(idx);
        open.set(true);
        request_animation_frame(move || {
            if let Some(input) = search_ref.get_untracked() {
                let _ = input.focus();
            }
        });
    };

    let pick = move |value: String| {
        on_select.run(value);
        close_popup();
        if let Some(root) = root_ref.get_untracked()
            && let Ok(Some(btn)) = root.query_selector("button.ss-trigger")
            && let Ok(el) = btn.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = el.focus();
        }
    };

    let on_keydown = move |e: web_sys::KeyboardEvent| {
        let key = e.key();
        let len = filtered.with_untracked(Vec::len);
        match key.as_str() {
            "ArrowDown" => {
                e.prevent_default();
                if len > 0 {
                    active.update(|i| *i = (*i + 1).min(len - 1));
                }
            }
            "ArrowUp" => {
                e.prevent_default();
                if len > 0 {
                    active.update(|i| *i = i.saturating_sub(1));
                }
            }
            "Home" => {
                e.prevent_default();
                active.set(0);
            }
            "End" => {
                e.prevent_default();
                active.set(len.saturating_sub(1));
            }
            "Enter" => {
                e.prevent_default();
                if let Some(item) =
                    filtered.with_untracked(|list| list.get(active.get_untracked()).cloned())
                {
                    pick(item.value);
                }
            }
            "Escape" => {
                e.prevent_default();
                e.stop_propagation();
                close_popup();
            }
            "Tab" => {
                close_popup();
            }
            _ => {}
        }
    };

    view! {
        <div
            class="ss-root"
            id=id
            data-value=move || selected.get()
            node_ref=root_ref
        >
            <button
                id=trigger_id
                type="button"
                class="ss-trigger"
                role="combobox"
                data-value=move || selected.get()
                aria-label=aria_label
                aria-haspopup="listbox"
                aria-expanded=move || open.get().to_string()
                aria-controls=list_id.clone()
                disabled=move || disabled.get()
                on:click=move |_| {
                    if open.get_untracked() {
                        close_popup();
                    } else {
                        open_popup();
                    }
                }
            >
                <span class="ss-trigger-label" dir="auto">{current_label}</span>
                <span class="ss-caret" aria-hidden="true">"▾"</span>
            </button>
            <Show when=move || open.get()>
                <div class="ss-popover" tabindex="-1">
                    <div class="ss-search-wrap">
                        <input
                            id=search_id.clone()
                            node_ref=search_ref
                            type="search"
                            class="ss-search"
                            placeholder=placeholder
                            aria-label=format!("Filter {aria_label}")
                            autocomplete="off"
                            spellcheck="false"
                            prop:value=move || query.get()
                            on:input=move |e| {
                                query.set(event_target_value(&e));
                                active.set(0);
                            }
                            on:keydown=on_keydown
                        />
                    </div>
                    <div
                        id=list_id.clone()
                        class="ss-listbox"
                        role="listbox"
                        tabindex="-1"
                        aria-label=aria_label
                        on:pointerdown=move |e| {
                            if let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                && target.closest("button.ss-option").ok().flatten().is_none()
                            {
                                e.stop_propagation();
                            }
                        }
                        on:mousedown=move |e| {
                            // Keep search input focus while dragging native scrollbar/arrows.
                            if let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                && target.closest("button.ss-option").ok().flatten().is_none()
                            {
                                e.stop_propagation();
                            }
                        }
                    >
                        {move || {
                            let rows = filtered.get();
                            if rows.is_empty() {
                                return view! {
                                    <div class="ss-empty" role="status">"No matching options"</div>
                                }.into_any();
                            }
                            let current = selected.get();
                            rows.into_iter()
                                .enumerate()
                                .map(|(idx, item)| {
                                    let val_click = item.value.clone();
                                    let val_sel = item.value.clone();
                                    let opt_id = format!("{id}-option-{}", item.value);
                                    let is_selected = item.value == current;
                                    let badge = item.badge.clone();
                                    let meta = item.meta.clone();
                                    view! {
                                        <button
                                            id=opt_id
                                            type="button"
                                            role="option"
                                            tabindex="-1"
                                            class="ss-option"
                                            class:selected=is_selected
                                            class:active=move || active.get() == idx
                                            aria-selected=move || (val_sel == selected.get()).to_string()
                                            on:mousedown=move |e| e.prevent_default()
                                            on:mouseenter=move |_| active.set(idx)
                                            on:click=move |_| pick(val_click.clone())
                                        >
                                            <span class="ss-option-main" dir="auto">{item.label}</span>
                                            <span class="ss-option-right">
                                                {(!meta.is_empty()).then(|| view! {
                                                    <span class="ss-option-code mono">{meta}</span>
                                                })}
                                                {badge.map(|b| view! {
                                                    <span class="ss-option-badge">{b}</span>
                                                })}
                                            </span>
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }}
                    </div>
                </div>
            </Show>
        </div>
    }
}
