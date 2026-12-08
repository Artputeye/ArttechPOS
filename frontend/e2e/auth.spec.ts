import { expect, test, type Page, type Route } from '@playwright/test'

const session = {
  access_token: 'e2e-access-token',
  token_type: 'Bearer',
  expires_in: 900,
  user: {
    id: 'e2e-user-1',
    username: 'e2e.manager',
    display_name: 'E2E Manager',
    roles: ['manager'],
    permissions: ['inventory.negative_stock.override'],
    password_reset_required: false,
  },
}

async function rejectInitialRefresh(route: Route) {
  await route.fulfill({
    status: 401,
    contentType: 'application/json',
    body: JSON.stringify({ code: 'unauthorized', message: 'Unauthorized' }),
  })
}

async function openLogin(page: Page) {
  await page.route('**/api/v1/auth/refresh', rejectInitialRefresh)
  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
}

test('shows login and switches between English and Thai', async ({ page }) => {
  await openLogin(page)

  await page.getByRole('button', { name: 'TH' }).click()
  await expect(page.getByRole('heading', { name: 'ยินดีต้อนรับกลับ' })).toBeVisible()
  await expect(page.getByLabel('ชื่อผู้ใช้หรืออีเมล')).toBeVisible()

  await page.getByRole('button', { name: 'EN' }).click()
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
})

test('shows a localized error after rejected credentials', async ({ page }) => {
  await openLogin(page)
  await page.route('**/api/v1/auth/login', async (route) => {
    await route.fulfill({
      status: 401,
      contentType: 'application/json',
      body: JSON.stringify({ code: 'unauthorized', message: 'Unauthorized' }),
    })
  })

  await page.getByLabel('Username or email').fill('wrong.user')
  await page.getByLabel('Password').fill('incorrect-password')
  await page.getByRole('button', { name: 'Sign in' }).click()

  await expect(page.getByRole('alert')).toHaveText('The username or password is incorrect.')
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
})

test('requires a password change after a manager reset and signs out after changing it', async ({ page }) => {
  const forcedSession = {
    ...session,
    user: { ...session.user, password_reset_required: true },
  }
  await page.route('**/api/v1/auth/refresh', rejectInitialRefresh)
  await page.route('**/api/v1/auth/login', async (route) => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: {
        'set-cookie': 'arttechpos_refresh=forced-reset-cookie; HttpOnly; SameSite=Strict; Path=/api/v1/auth',
      },
      body: JSON.stringify(forcedSession),
    })
  })
  await page.route('**/api/v1/auth/password/change', async (route) => {
    expect(route.request().headers().authorization).toBe('Bearer e2e-access-token')
    expect(route.request().postDataJSON()).toEqual({
      current_password: 'temporary-password',
      new_password: 'permanent-password-2026',
    })
    await route.fulfill({
      status: 204,
      headers: {
        'set-cookie': 'arttechpos_refresh=; Max-Age=0; HttpOnly; SameSite=Strict; Path=/api/v1/auth',
      },
    })
  })

  await page.goto('/')
  await page.getByLabel('Username or email').fill('e2e.manager')
  await page.getByLabel('Password').fill('temporary-password')
  await page.getByRole('button', { name: 'Sign in' }).click()

  await expect(page.getByRole('alert')).toHaveText(
    'Your Manager reset your password. Choose a new password to continue.',
  )
  await page.getByLabel('Current password').fill('temporary-password')
  await page.getByLabel('New password', { exact: true }).fill('permanent-password-2026')
  await page.getByLabel('Confirm new password', { exact: true }).fill('permanent-password-2026')
  await page.getByRole('button', { name: 'Update password' }).click()

  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
  await expect(page.getByRole('status')).toHaveText(
    'Password changed. Please sign in again with your new password.',
  )
})
test('logs in, restores the HttpOnly refresh session after reload, and logs out', async ({ page, context }) => {
  let loginCalls = 0
  let refreshCalls = 0
  let logoutCalls = 0

  await page.route('**/api/v1/auth/refresh', async (route) => {
    refreshCalls += 1
    const cookie = route.request().headers().cookie ?? ''
    if (!cookie.includes('arttechpos_refresh=e2e-refresh-cookie')) {
      await rejectInitialRefresh(route)
      return
    }
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(session),
    })
  })

  await page.route('**/api/v1/auth/login', async (route) => {
    loginCalls += 1
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: {
        'set-cookie': 'arttechpos_refresh=e2e-refresh-cookie; HttpOnly; SameSite=Strict; Path=/api/v1/auth',
        'cache-control': 'no-store',
      },
      body: JSON.stringify(session),
    })
  })

  await page.route('**/api/v1/auth/logout', async (route) => {
    logoutCalls += 1
    const headers = route.request().headers()
    expect(headers.cookie ?? '').toContain('arttechpos_refresh=e2e-refresh-cookie')
    expect(headers['x-arttechpos-request']).toBe('1')
    await route.fulfill({
      status: 204,
      headers: {
        'set-cookie': 'arttechpos_refresh=; Max-Age=0; HttpOnly; SameSite=Strict; Path=/api/v1/auth',
      },
    })
  })

  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
  await page.getByLabel('Username or email').fill('e2e.manager')
  await page.getByLabel('Password').fill('e2e-password-not-real')
  await page.getByRole('button', { name: 'Sign in' }).click()

  await expect(page.getByRole('heading', { name: 'Hello, E2E Manager' })).toBeVisible()
  await expect(page.getByText('manager', { exact: true })).toBeVisible()
  expect(loginCalls).toBe(1)

  const refreshCookie = (await context.cookies()).find((cookie) => cookie.name === 'arttechpos_refresh')
  expect(refreshCookie).toMatchObject({ httpOnly: true, sameSite: 'Strict', path: '/api/v1/auth' })

  await page.reload()
  await expect(page.getByRole('heading', { name: 'Hello, E2E Manager' })).toBeVisible()
  expect(refreshCalls).toBeGreaterThanOrEqual(2)

  await page.getByRole('button', { name: 'Sign out' }).click()
  await expect(page.getByRole('heading', { name: 'Welcome back' })).toBeVisible()
  expect(logoutCalls).toBe(1)
  expect((await context.cookies()).some((cookie) => cookie.name === 'arttechpos_refresh')).toBe(false)
})


test('Manager can configure the business identity and its operating branch', async ({ page }) => {
  const managerSession = {
    ...session,
    user: { ...session.user, permissions: ['business.read', 'business.update'] },
  }
  const savedPayload: { value: Record<string, unknown> | null } = { value: null }

  await page.route('**/api/v1/auth/refresh', rejectInitialRefresh)
  await page.route('**/api/v1/auth/login', async (route) => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: { 'set-cookie': 'arttechpos_refresh=business-setup-cookie; HttpOnly; SameSite=Strict; Path=/api/v1/auth' },
      body: JSON.stringify(managerSession),
    })
  })
  await page.route('**/api/v1/business/', async (route) => {
    if (route.request().method() === 'GET') {
      await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ configured: false, business: null, branch: null }) })
      return
    }
    const payload = route.request().postDataJSON() as Record<string, unknown>
    savedPayload.value = payload
    const business = payload.business as Record<string, unknown>
    const branch = payload.branch as Record<string, unknown>
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        configured: true,
        business: {
          id: 'business-e2e-id', ...business,
          trade_name: business.trade_name || null,
          head_office_code: business.head_office_code || null,
          subdistrict: business.subdistrict || null,
          district: business.district || null,
          province: business.province || null,
          postal_code: business.postal_code || null,
          phone: business.phone || null,
          email: business.email || null,
          default_currency: 'THB',
          created_at: '2026-12-07T00:00:00Z',
          updated_at: '2026-12-07T00:00:00Z',
        },
        branch: {
          id: 'branch-e2e-id', ...branch,
          address_line: branch.address_line || null,
          subdistrict: branch.subdistrict || null,
          district: branch.district || null,
          province: branch.province || null,
          postal_code: branch.postal_code || null,
          phone: branch.phone || null,
          email: branch.email || null,
          created_at: '2026-12-07T00:00:00Z',
          updated_at: '2026-12-07T00:00:00Z',
        },
      }),
    })
  })

  await page.goto('/')
  await page.getByLabel('Username or email').fill('e2e.manager')
  await page.getByLabel('Password').fill('e2e-password-not-real')
  await page.getByRole('button', { name: 'Sign in' }).click()
  await expect(page.getByRole('heading', { name: 'Business profile & branch' })).toBeVisible()
  await page.getByLabel('Registered legal name').fill('Arttech Retail Co., Ltd.')
  await page.getByLabel('Trading name').fill('ARTTECH')
  await page.getByLabel('13-digit tax identification number').fill('1234567890123')
  await page.getByLabel('Address', { exact: true }).first().fill('1 Test Road')
  await page.getByLabel('Branch code').fill('00000')
  await page.getByLabel('Branch name').fill('Head Office')
  await page.getByLabel('Registered for VAT').check()
  await page.getByRole('button', { name: 'Save business settings' }).click()
  await expect(page.getByRole('status')).toHaveText('Business and branch settings saved.')
  expect(savedPayload.value?.business).toMatchObject({ legal_name: 'Arttech Retail Co., Ltd.', tax_id: '1234567890123', vat_registered: true })
  expect(savedPayload.value?.branch).toMatchObject({ branch_code: '00000', name: 'Head Office', is_head_office: true })
})

test('completes a POS sale with split tender and refreshes recent sales', async ({ page }) => {
  const salesSession = {
    ...session,
    user: {
      ...session.user,
      permissions: ['sales.read', 'sales.create', 'inventory.negative_stock.override'],
    },
  }
  const sellable = {
    product_id: 'product-beer-1',
    product_unit_id: 'product-unit-bottle-1',
    sku: 'BEER-001',
    product_name: 'Integration Beer',
    barcode: '885000000001',
    unit_code: 'btl',
    unit_name: 'Bottle',
    unit_precision: 0,
    conversion_factor: '1',
    base_unit_code: 'btl',
    base_unit_name: 'Bottle',
    base_precision: 0,
    quantity_on_hand: '94',
    unit_price: '65.0000',
    track_stock: true,
  }
  const sale = {
    id: 'sale-e2e-1',
    sale_no: 'S-20261208-00000001',
    status: 'posted',
    currency: 'THB',
    subtotal: '65.0000',
    discount_total: '0.0000',
    tax_total: '0.0000',
    grand_total: '65.0000',
    tax_status: 'not_registered',
    occurred_at: '2026-12-08T02:00:00Z',
  }
  let posted = false

  await page.route('**/api/v1/auth/refresh', rejectInitialRefresh)
  await page.route('**/api/v1/auth/login', async route => {
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: { 'set-cookie': 'arttechpos_refresh=sales-e2e-cookie; HttpOnly; SameSite=Strict; Path=/api/v1/auth' },
      body: JSON.stringify(salesSession),
    })
  })
  await page.route('**/api/v1/sales/products*', async route => {
    await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify([sellable]) })
  })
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
  await page.route('**/api/v1/sales/checkout', async route => {
    expect(route.request().headers().authorization).toBe('Bearer e2e-access-token')
    expect(route.request().postDataJSON()).toMatchObject({
      lines: [{ product_unit_id: 'product-unit-bottle-1', quantity: '1' }],
      payments: [
        { method: 'cash', amount: '50', amount_received: '100' },
        { method: 'bank_transfer', amount: '15' },
      ],
    })
    posted = true
    await route.fulfill({
      status: 201,
      contentType: 'application/json',
      body: JSON.stringify({
        sale,
        payments: [
          { method: 'cash', amount: '50.0000', amount_received: '100.0000', change_amount: '50.0000' },
          { method: 'bank_transfer', amount: '15.0000', amount_received: null, change_amount: '0.0000' },
        ],
        idempotent_replay: false,
      }),
    })
  })

  await page.goto('/')
  await page.getByLabel('Username or email').fill('e2e.manager')
  await page.getByLabel('Password').fill('test-password')
  await page.getByRole('button', { name: 'Sign in' }).click()

  await expect(page.getByRole('heading', { name: 'Sales terminal' })).toBeVisible()
  await page.getByRole('button', { name: /Integration Beer/ }).click()
  await expect(page.getByText('Current sale')).toBeVisible()
  await page.getByRole('button', { name: 'Add split payment' }).click()

  const amounts = page.getByLabel('Amount applied')
  await amounts.nth(0).fill('50')
  await amounts.nth(1).fill('15')
  await page.getByLabel('Cash received').fill('100')
  await page.getByRole('button', { name: 'Complete sale' }).click()

  await expect(page.getByRole('status')).toHaveText('Sale S-20261208-00000001 completed.')
  await expect(page.getByRole('button', { name: 'S-20261208-00000001' })).toBeVisible()
  await page.getByRole('button', { name: 'S-20261208-00000001' }).click()
  await expect(page.getByRole('heading', { name: 'Receipt details' })).toBeVisible()
  await expect(page.getByText('ARTTECH Retail Co., Ltd.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Print receipt' })).toBeVisible()
  await page.getByRole('button', { name: 'Close' }).click()
})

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
  await expect(page.locator('span').filter({ hasText: /^Not VAT registered$/ })).toBeVisible()
  await page.getByLabel('VAT registration status').selectOption('registered')
  await page.getByLabel('Reason for change').fill('VAT registration approved by Revenue Department')
  await page.getByRole('button', { name: 'Save new version' }).click()
  await expect(page.getByRole('status')).toHaveText('Tax configuration version saved.')
  await expect(page.locator('span').filter({ hasText: /^VAT registered$/ })).toBeVisible()
})