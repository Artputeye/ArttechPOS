# ADR 0005: Bilingual UI localization (English and Thai)

- Status: Accepted
- Date: 2026-12-04

## Context

ArttechPOS is intended for use in Thailand while retaining an English-first interface that can support broader use. UI wording must remain consistent across POS and back-office modules.

## Decision

- English (en) is the default UI language.
- Thai (th) and English are supported and selectable by each user.
- Persist the selected language as a user preference and restore it across sessions/devices after authentication. A documented fallback may use the application default when no preference exists.
- Centralize translation resources and lookup in the frontend localization layer. Feature components must use stable translation keys for user-visible labels, navigation, validation messages, notifications, and empty/loading/error states.
- Apply the policy consistently to POS, dashboard, catalogue, inventory, purchasing, sales, tax, reports, users, and settings.
- Locale controls presentation of system UI, dates, numbers, and formatting. THB remains the initial business currency; business timezone remains Asia/Bangkok.
- Do not automatically translate user-entered business data such as product names, customer names, supplier names, SKU, or custom unit labels. Preserve and display the stored value.
- Translation resources must have a defined fallback (English) for missing keys; missing translations should be detectable during development/testing.

## Consequences

- UI text is not embedded directly in feature components when it should be localized.
- User preference is independent per user and must not alter another user's interface.
- Both locales require UI and end-to-end coverage, including fallback and persistence behavior.
- Localization is a cross-cutting frontend capability and should be established in the foundation phase before feature screens proliferate.
