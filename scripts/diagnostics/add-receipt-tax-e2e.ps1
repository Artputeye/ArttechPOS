$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='frontend/e2e/auth.spec.ts'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace("tax_status: 'not_configured',","tax_status: 'not_registered',")
$anchor=@'
  await page.route('**/api/v1/sales/recent', async route => {
    await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(posted ? [sale] : []) })
  })
'@
$detail=@'
  await page.route('**/api/v1/sales/recent', async route => {
    await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(posted ? [sale] : []) })
  })
  await page.route('**/api/v1/sales/sale-e2e-1', async route => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        sale,
        identity: {
          business_legal_name: 'ARTTECH Retail Co., Ltd.',
          business_trade_name: 'ARTTECH',
          business_tax_id: '1234567890123',
          business_address: '1 Test Road, Bangkok',
          branch_code: '00000',
          branch_name: 'Head Office',
          branch_address: '1 Test Road, Bangkok',
          cashier_display_name: 'E2E Manager',
        },
        lines: [{
          id: 'sale-line-e2e-1',
          product_name: 'Integration Beer',
          sku: 'BEER-001',
          entered_quantity: '1',
          entered_unit_code: 'BTL',
          entered_unit_name: 'Bottle',
          unit_price: '65.0000',
          line_total: '65.0000',
        }],
        payments: [{ method: 'cash', amount: '65.0000', amount_received: '100.0000', change_amount: '35.0000' }],
        adjustments: [],
      }),
    })
  })
'@
if(-not $s.Contains($anchor)){throw 'POS recent E2E route anchor missing'}
$s=$s.Replace($anchor,$detail)
$anchor=@'
  await expect(page.getByRole('status')).toHaveText('Sale S-20261208-00000001 completed.')
  await expect(page.getByRole('cell', { name: 'S-20261208-00000001' })).toBeVisible()
})
'@
$new=@'
  await expect(page.getByRole('status')).toHaveText('Sale S-20261208-00000001 completed.')
  await expect(page.getByRole('button', { name: 'S-20261208-00000001' })).toBeVisible()
  await page.getByRole('button', { name: 'S-20261208-00000001' }).click()
  await expect(page.getByRole('heading', { name: 'Receipt details' })).toBeVisible()
  await expect(page.getByText('ARTTECH Retail Co., Ltd.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Print receipt' })).toBeVisible()
  await page.getByRole('button', { name: 'Close' }).click()
})
'@
if(-not $s.Contains($anchor)){throw 'POS receipt E2E assertion anchor missing'}
$s=$s.Replace($anchor,$new)
$taxTest=@'

test('Manager can review and version VAT registration settings without backdating', async ({ page }) => {
  const taxSession = {
    ...session,
    user: { ...session.user, permissions: ['tax.manage'] },
  }
  let saved = false
  await page.route('**/api/v1/auth/refresh', rejectInitialRefresh)
  await page.route('**/api/v1/auth/login', async route => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: { 'set-cookie': 'arttechpos_refresh=tax-e2e-cookie; HttpOnly; SameSite=Strict; Path=/api/v1/auth' },
      body: JSON.stringify(taxSession),
    })
  })
  await page.route('**/api/v1/tax/current', async route => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        id: 'tax-config-e2e-1',
        version: saved ? 2 : 1,
        vat_registration_status: saved ? 'registered' : 'not_registered',
        tax_calculation_mode: saved ? 'vat_inclusive' : 'not_applicable',
        effective_at: '2026-12-08T05:00:00Z',
        reason: saved ? 'VAT registration approved by Revenue Department' : 'Initial non-VAT setup',
        created_at: '2026-12-08T05:00:00Z',
      }),
    })
  })
  await page.route('**/api/v1/tax/', async route => {
    expect(route.request().method()).toBe('POST')
    expect(route.request().postDataJSON()).toMatchObject({
      vat_registration_status: 'registered',
      tax_calculation_mode: 'vat_inclusive',
      reason: 'VAT registration approved by Revenue Department',
    })
    saved = true
    await route.fulfill({
      status: 201,
      contentType: 'application/json',
      body: JSON.stringify({
        id: 'tax-config-e2e-2',
        version: 2,
        vat_registration_status: 'registered',
        tax_calculation_mode: 'vat_inclusive',
        effective_at: '2026-12-08T05:00:00Z',
        reason: 'VAT registration approved by Revenue Department',
        created_at: '2026-12-08T05:00:00Z',
      }),
    })
  })

  await page.goto('/')
  await page.getByLabel('Username or email').fill('e2e.manager')
  await page.getByLabel('Password').fill('e2e-password-not-real')
  await page.getByRole('button', { name: 'Sign in' }).click()

  await expect(page.getByRole('heading', { name: 'Tax registration' })).toBeVisible()
  await expect(page.getByText('Not VAT registered')).toBeVisible()
  await page.getByLabel('VAT registration status').selectOption('registered')
  await page.getByLabel('Reason for change').fill('VAT registration approved by Revenue Department')
  await page.getByRole('button', { name: 'Save new version' }).click()
  await expect(page.getByRole('status')).toHaveText('Tax configuration version saved.')
  await expect(page.getByText('VAT registered', { exact: true })).toBeVisible()
})
'@
$s += $taxTest
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
