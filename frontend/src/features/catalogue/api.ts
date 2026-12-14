import { AuthApiError } from '../../auth/api'

export interface CategoryRecord { id: string; parent_id: string | null; code: string | null; name: string; is_active: boolean }
export interface UnitRecord { id: string; code: string; name: string; decimal_places: number; is_active: boolean; sort_order: number }
export interface ProductRecord {
  id: string; category_id: string | null; sku: string; name: string; description: string | null;
  product_type: string; base_unit_id: string; base_unit_code: string; base_unit_name: string;
  cost_price: string; base_price: string; track_stock: boolean; is_active: boolean; quantity_on_hand: string; image_url: string | null; barcode: string | null;
}
export interface ProductUnitRecord {
  id: string; unit_id: string; unit_code: string; unit_name: string; decimal_places: number;
  conversion_factor: string; can_purchase: boolean; can_sell: boolean; is_base_unit: boolean;
}
export interface ProductInput {
  category_id: string | null; sku: string; name: string; description: string | null;
  product_type: 'stock'; base_unit_id: string; cost_price: string; base_price: string;
  track_stock: true; barcode: string | null;
  units: Array<{ unit_id: string; conversion_factor: string; can_purchase: boolean; can_sell: boolean; price: string | null }>
}
export interface ProductUpdateInput {
  category_id: string | null; sku: string; name: string; description: string | null;
  cost_price: string; base_price: string; barcode: string | null;
}

async function request<T>(token: string, path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch('/api/v1/catalogue' + path, {
    method, credentials: 'same-origin',
    headers: { Authorization: 'Bearer ' + token, ...(body ? { 'Content-Type': 'application/json' } : {}) },
    ...(body ? { body: JSON.stringify(body) } : {}),
  })
  if (!response.ok) {
    let message = 'Request failed'
    try { const error = await response.json() as { message?: string }; if (error.message) message = error.message } catch { /* generic fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as T
}
export const loadCategories = (token: string) => request<CategoryRecord[]>(token, '/categories')
export const loadUnits = (token: string) => request<UnitRecord[]>(token, '/units')
export const loadProducts = (token: string) => request<ProductRecord[]>(token, '/products')
export const loadProductUnits = (token: string, productId: string) => request<ProductUnitRecord[]>(token, '/products/' + encodeURIComponent(productId) + '/units')
export const createCategory = (token: string, body: { code: string | null; name: string; parent_id: string | null }) =>
  request<CategoryRecord>(token, '/categories', 'POST', body)
export const createUnit = (token: string, body: { code: string; name: string; decimal_places: number; sort_order: number }) =>
  request<UnitRecord>(token, '/units', 'POST', body)
export const updateUnit = (token: string, unitId: string, body: { code: string; name: string; decimal_places: number; sort_order: number }) =>
  request<UnitRecord>(token, '/units/' + encodeURIComponent(unitId), 'PUT', body)
export const createProduct = (token: string, body: ProductInput) => request<ProductRecord>(token, '/products', 'POST', body)
export const updateProduct = (token: string, productId: string, body: ProductUpdateInput) => request<ProductRecord>(token, '/products/' + encodeURIComponent(productId), 'PUT', body)
export const deactivateProduct = (token: string, productId: string) => request<{ is_active: boolean }>(token, '/products/' + encodeURIComponent(productId), 'DELETE')
export async function uploadProductImage(token: string, productId: string, file: File): Promise<{ image_url: string }> {
  const body = new FormData()
  body.append('file', file)
  const response = await fetch('/api/v1/catalogue/products/' + encodeURIComponent(productId) + '/image', {
    method: 'POST', credentials: 'same-origin', headers: { Authorization: 'Bearer ' + token }, body,
  })
  if (!response.ok) {
    let message = 'Image upload failed'
    try { const error = await response.json() as { message?: string }; if (error.message) message = error.message } catch { /* fallback */ }
    throw new AuthApiError(message, response.status)
  }
  return await response.json() as { image_url: string }
}
