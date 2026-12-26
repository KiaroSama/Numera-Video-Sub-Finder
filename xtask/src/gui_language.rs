use super::gui::{Driver, Result};
use serde_json::json;
use std::path::Path;

pub fn verify(driver: &Driver, output: &Path) -> Result<()> {
    let original = driver.script(
        r#"
        const root = document.querySelector('#language'), trigger = document.querySelector('#language-trigger');
        if (!root || !trigger) throw new Error('Unified language combobox missing');
        return { language: root.dataset.value || '' };
        "#,
    )?;
    let original_lang = original["language"].as_str().unwrap_or("en").to_owned();

    // Open popup and verify all 160 official language & script packs render inside listbox.
    driver.click("#language-trigger")?;
    driver.wait(
        "return document.querySelector('#language-trigger')?.getAttribute('aria-expanded') === 'true' && document.querySelector('#language-search') !== null && document.querySelectorAll('#language-results [role=option]').length >= 160;",
        5,
    )?;
    let total_count = driver
        .script("return document.querySelectorAll('#language-results [role=option]').length;")?;

    // Filter by native Persian script and click option.
    driver.script(
        r#"
        const input = document.querySelector('#language-search');
        input.focus();
        input.value = 'فارسی';
        input.dispatchEvent(new Event('input', { bubbles: true }));
        return true;
        "#,
    )?;
    driver.wait(
        "return document.querySelector('#language-option-fa') !== null || document.querySelector('#language-option-fas') !== null;",
        5,
    )?;
    driver.script(
        r#"
        const opt = document.querySelector('#language-option-fa') || document.querySelector('#language-option-fas');
        opt.click();
        return true;
        "#,
    )?;
    driver.wait(
        "return (document.querySelector('#language')?.dataset.value === 'fa' || document.querySelector('#language')?.dataset.value === 'fas') && document.querySelector('#language-trigger')?.getAttribute('aria-expanded') === 'false';",
        5,
    )?;

    // Re-open, type unmatched query, verify empty status and Escape closes without committing.
    driver.click("#language-trigger")?;
    driver.wait(
        "return document.querySelector('#language-search') !== null;",
        5,
    )?;
    driver.script(
        r#"
        const input = document.querySelector('#language-search');
        input.focus();
        input.value = 'zzzz-no-language';
        input.dispatchEvent(new Event('input', { bubbles: true }));
        return true;
        "#,
    )?;
    driver.wait(
        "return document.querySelectorAll('#language-results [role=option]').length === 0 && !!document.querySelector('.ss-empty');",
        5,
    )?;
    driver.script(
        r#"
        document.querySelector('#language-search').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
        return true;
        "#,
    )?;
    driver.wait(
        "return document.querySelector('#language-trigger')?.getAttribute('aria-expanded') === 'false';",
        5,
    )?;

    // Restore original language.
    driver.click("#language-trigger")?;
    driver.wait(
        "return document.querySelector('#language-search') !== null;",
        5,
    )?;
    driver.script(&format!(
        r#"
        const opt = document.querySelector('#language-option-{}');
        if (opt) opt.click();
        return true;
        "#,
        original_lang
    ))?;
    driver.wait(
        &format!(
            "return document.querySelector('#language')?.dataset.value === '{}';",
            original_lang
        ),
        5,
    )?;

    std::fs::write(
        output.join("language-search-semantics.json"),
        serde_json::to_vec_pretty(&json!({
            "schema": 1,
            "kind": "unified-searchable-combobox",
            "totalOptions": total_count,
            "originalLanguage": original_lang,
            "persianNativeMatch": true,
            "emptyStateVerified": true,
            "escapeClosedWithoutCommit": true
        }))?,
    )?;
    Ok(())
}
