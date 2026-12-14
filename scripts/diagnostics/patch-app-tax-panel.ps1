$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$nl=[Environment]::NewLine
$p='frontend/src/App.tsx'
$s=[IO.File]::ReadAllText($p,$enc)
$old="import { SalesTerminal } from './features/sales/SalesTerminal'"
if(-not $s.Contains($old)){throw 'SalesTerminal import not found'}
$s=$s.Replace($old,$old+$nl+"import { TaxConfigurationPanel } from './features/tax/TaxConfigurationPanel'")
$old='<SalesTerminal accessToken={accessToken} canCreate={user.permissions.includes(''sales.create'')} />'
if(-not $s.Contains($old)){throw 'SalesTerminal component not found'}
$s=$s.Replace($old,'<SalesTerminal accessToken={accessToken} canCreate={user.permissions.includes(''sales.create'')} canRefund={user.permissions.includes(''sales.refund'')} />')
$anchor="            {user.permissions.includes('business.read') && accessToken && !user.password_reset_required && ("
$pos=$s.IndexOf($anchor)
if($pos -lt 0){throw 'Business panel insertion anchor not found'}
$tax="            {user.permissions.includes('tax.manage') && accessToken && !user.password_reset_required && ("+$nl+"              <TaxConfigurationPanel accessToken={accessToken} />"+$nl+"            )}"+$nl
$s=$s.Insert($pos,$tax)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
