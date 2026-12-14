$p='frontend/src/features/sales/api.ts'
$s=[IO.File]::ReadAllText($p,[Text.Encoding]::UTF8)
$s += @'

export interface SaleDetail {
  sale: SaleSummary
  identity: {
    business_legal_name: string | null
    business_trade_name: string | null
    business_tax_id: string | null
    business_address: string | null
    branch_code: string | null
    branch_name: string | null
    branch_address: string | null
    cashier_display_name: string | null
  }
  lines: Array<{
    id: string
    product_name: string
    sku: string
    entered_quantity: string
    entered_unit_code: string
    entered_unit_name: string
    unit_price: string
    line_total: string
  }>
  payments: Array<{ method: string; amount: string; amount_received: string | null; change_amount: string }>
  adjustments: Array<{
    adjustment_no: string
    adjustment_type: string
    reason: string
    refund_total: string
    occurred_at: string
  }>
}
export const loadSaleDetail = (token: string, saleId: string) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId))
export const voidSale = (token: string, saleId: string, body: {
  idempotency_key: string; reason: string; refund_method: string
}) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId) + '/void', 'POST', body)
export const refundSale = (token: string, saleId: string, body: {
  idempotency_key: string; reason: string; refund_method: string
  lines: Array<{ sale_item_id: string; quantity: string }>
}) => request<SaleDetail>(token, '/' + encodeURIComponent(saleId) + '/refund', 'POST', body)

'@
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
