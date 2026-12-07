# ADR 0004: Configurable product units and base-unit stock conversion

- Status: Accepted
- Date: 2026-12-04

## Context

The business may receive a product in a bulk package and sell it in either bulk or smaller units. Purchases and sales can use different units, so all stock movements must affect one consistent balance.

## Decision

Provide configurable unit master data and a Product Units Settings screen. Each product has exactly one base stock unit. Configure the units that may be used to purchase or sell that product separately, each with a direct conversion factor to the base unit and its own price.

Example: Singha beer uses bottle as its base stock unit. One case contains 24 bottles. Receiving 5 cases adds 120 bottles to stock. Selling 2 bottles deducts 2; selling 1 case deducts 24. The stock balance is always expressed in bottles, regardless of the unit used on the purchase or sale document.

A product-unit mapping includes the unit, conversion factor, purchase/sale eligibility, active status, and ordering. A unit may be available for purchasing, selling, or both. Price is associated with the product-unit mapping so case and bottle can have different prices.

The generic unit catalogue is reusable, but conversion factors belong to the product. A case of one product may contain 12 items while another contains 24. Each unit has configured decimal precision from 0 through 4. Validate entered quantity against selected-unit precision and converted base quantity against base-unit precision. Reject invalid precision; never silently round stock quantities.

On posting a purchase or sale, preserve selected unit, entered quantity, conversion factor, resulting base quantity, and unit/base-unit labels as immutable line snapshots. Stock movements and stock balances use only base-unit quantities. Historical records remain stable when settings change.

Conversion is direct from a product purchase/selling unit to its base unit only. No conversion chains, automatic conversion between unrelated units, or multiple base units are supported in v1. A conversion factor used in a posted transaction must not be edited in place; deactivate the old mapping and create a new controlled mapping.

## Consequences

- Receiving and selling in different units update one stock balance consistently.
- A product can have different prices for bottle, pack, case, box, roll, or other configured units.
- Product-unit settings and conversion-factor changes require authorization and audit.
- Historical purchases, sales, and tax documents preserve the exact units and conversion used at transaction time.
- Frontend and backend validate unit precision and conversion; the server remains authoritative online and on sync.

## Mapping versioning

When a conversion factor has been used by a posted transaction, retain that mapping row permanently. To change the factor, deactivate the old mapping and insert a new mapping version. Only one mapping for a given product/unit pair may be active at a time. Historical sale and purchase lines continue to reference their original mapping and immutable snapshots.
