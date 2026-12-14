$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$nl=[Environment]::NewLine
$p='frontend/src/features/sales/SalesTerminal.tsx'
$s=[IO.File]::ReadAllText($p,$enc)
function Rep($old,$new) {
 if(-not $script:s.Contains($old)){throw "Expected SalesTerminal snippet not found"}
 $script:s=$script:s.Replace($old,$new)
}
Rep "import { checkout, loadRecentSales, loadSellableProducts, type SaleSummary, type SellableProduct } from './api'" ("import { checkout, loadRecentSales, loadSellableProducts, type SaleSummary, type SellableProduct } from './api'"+$nl+"import { SaleReceiptDialog } from './SaleReceiptDialog'")
Rep "type Props = { accessToken: string; canCreate: boolean }" "type Props = { accessToken: string; canCreate: boolean; canRefund: boolean }"
Rep "export function SalesTerminal({ accessToken, canCreate }: Props) {" "export function SalesTerminal({ accessToken, canCreate, canRefund }: Props) {"
Rep "  const [feedback, setFeedback] = useState('')" ("  const [feedback, setFeedback] = useState('')"+$nl+"  const [selectedSaleId, setSelectedSaleId] = useState<string | null>(null)")
Rep '<td className="py-2 font-medium">{sale.sale_no}</td>' '<td className="py-2 font-medium"><button type="button" onClick={() => setSelectedSaleId(sale.id)} className="text-slate-900 underline decoration-slate-300 underline-offset-2 hover:decoration-slate-900">{sale.sale_no}</button></td>'
Rep '<td className="py-2 text-right text-slate-500">{sale.status}</td>' '<td className="py-2 text-right text-slate-500">{t("sales.statuses." + sale.status, { defaultValue: sale.status })}</td>'
Rep '    <section className="space-y-5 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">' ('    <> '+$nl+'    <section className="space-y-5 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-6">')
Rep '    </section>' ('    </section>'+$nl+'    {selectedSaleId && <SaleReceiptDialog accessToken={accessToken} saleId={selectedSaleId} canRefund={canRefund} onClose={() => setSelectedSaleId(null)} onChanged={refresh} />}' + $nl + '    </>')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
