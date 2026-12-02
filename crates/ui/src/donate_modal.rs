#[cfg(target_arch = "wasm32")]
use crate::state::Ui;
#[cfg(target_arch = "wasm32")]
use gloo_timers::callback::Timeout;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{JsFuture, spawn_local};

const EVM: &str = "0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef";
const WALLETS: [(&str, &str, &str); 8] = [
    (
        "Bitcoin (BTC)",
        "Bitcoin",
        "bc1qmth5m03pu5hujw5xw5jmywam3jj3sqwqupesdt",
    ),
    ("USDT, BNB, USDC, etc.", "BEP20", EVM),
    (
        "USDT, TRX, USDC, etc.",
        "TRC20",
        "TWBA3xFTqgZAeAYMxqo85xWnzvty3DcAhw",
    ),
    ("Ethereum (ETH)", "ERC20", EVM),
    (
        "TON",
        "TON",
        "UQCN8Umo_OfOWqImZetQsrNStPcmLkMAKajFyiCOhso23NDb",
    ),
    (
        "Litecoin (LTC)",
        "LTC",
        "ltc1qntqnnrunadurnw4cshv3qgspywrueyyeyngwuy",
    ),
    (
        "Solana (SOL)",
        "Solana",
        "7B2wkczUjmkDhETwQuknBL8sUsbuV7nErxc317TmQuwR",
    ),
    ("Polygon (POL)", "Polygon", EVM),
];

#[cfg(test)]
#[test]
fn donate_wallets_match_readme_table() {
    let mut lines = include_str!("../../../README.md").lines();
    assert!(lines.any(|line| line == "## Donate"));
    let rows = lines
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| {
            let mut columns = line.strip_prefix('|')?.strip_suffix('|')?.split('|');
            let currency = columns.next()?.trim();
            let network = columns.next()?.trim();
            let address = columns
                .next()?
                .trim()
                .strip_prefix('`')?
                .strip_suffix('`')?;
            (columns.next().is_none()).then_some((currency, network, address))
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, WALLETS);
}

#[cfg(target_arch = "wasm32")]
#[component]
pub(crate) fn DonateModal(ui: Ui) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let open = ui.studio.donate_open;
    Effect::new(move |_| {
        let visible = open.get();
        if let Some(dialog) = dialog.get() {
            if visible && !dialog.open() {
                let _ = dialog.show_modal();
            } else if !visible && dialog.open() {
                dialog.close();
            }
        }
    });
    view! {
        <dialog id="donate-dialog" class="donate-dialog" node_ref=dialog aria-labelledby="donate-title"
            aria-describedby="donate-notice" on:cancel=move |event: web_sys::Event| {
                event.prevent_default(); open.set(false);
            }>
            <h2 id="donate-title" tabindex="-1" autofocus>"Support & Donate"</h2>
            <p>"Thank you for using Numera Video Sub Finder. If this project saves you time or helps your work, optional donations help support ongoing maintenance and signed releases."</p>
            <p id="donate-notice"><strong>"Match the network before sending a donation."</strong></p>
            <table class="donate-table">
                <caption class="sr-only">"Donation wallet addresses"</caption>
                <thead><tr><th scope="col">"Currency / Network"</th><th scope="col">"Address"</th></tr></thead>
                <tbody>{WALLETS.into_iter().map(|(currency, network, address)| {
                    let status = RwSignal::new("");
                    let timer = StoredValue::new_local(None::<Timeout>);
                    let copy = move |_| {
                        timer.set_value(None);
                        status.set("Copying");
                        let write = web_sys::window().map(|window| window.navigator().clipboard().write_text(address));
                        spawn_local(async move {
                            let copied = if let Some(write) = write { JsFuture::from(write).await.is_ok() } else { false };
                            if status.is_disposed() {
                                return;
                            }
                            status.set(if copied { "Copied" } else { "Copy failed. Select the address to copy it manually." });
                            if copied {
                                timer.set_value(Some(Timeout::new(1500, move || { let _ = status.try_set(""); })));
                            }
                        });
                    };
                    view! {
                        <tr><th scope="row">{currency}<small>{network}</small></th>
                            <td><div class="donate-address"><code>{address}</code>
                                <button type="button" id=format!("copy-wallet-{network}")
                                    aria-label=format!("Copy {currency} address on {network}")
                                    aria-disabled=move ||(status.get() == "Copying").to_string()
                                    on:click=move |event| { if status.get_untracked() != "Copying" { copy(event); } }>
                                    {move || match status.get() { "Copied" => "Copied", "Copying" => "Copying", _ => "Copy" }}
                                </button>
                                <span class=move || if status.get().starts_with("Copy failed") { "donate-copy-error" } else { "sr-only" }
                                    role="status">{move ||status.get()}</span>
                            </div></td>
                        </tr>
                    }
                }).collect_view()}</tbody>
            </table>
            <div class="dialog-actions"><button type="button" on:click=move |_|open.set(false)>"Close"</button></div>
        </dialog>
    }
}
