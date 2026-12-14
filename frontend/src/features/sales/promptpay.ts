export function normalizePromptPayPhone(input: string): string {
  const digits = input.trim().replaceAll(' ', '').replaceAll('-', '').replaceAll('\t', '')
  if (!/^0[689][0-9]{8}$/.test(digits)) {
    throw new Error('Invalid PromptPay mobile number')
  }
  return digits
}

function tlv(tag: string, value: string): string {
  const length = new TextEncoder().encode(value).length
  if (length > 99) throw new Error('PromptPay field is too long')
  return tag + String(length).padStart(2, '0') + value
}

function crc16CcittFalse(value: string): string {
  let crc = 0xffff
  for (const byte of new TextEncoder().encode(value)) {
    crc ^= byte << 8
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc & 0x8000) !== 0 ? ((crc << 1) ^ 0x1021) & 0xffff : (crc << 1) & 0xffff
    }
  }
  return crc.toString(16).toUpperCase().padStart(4, '0')
}

function formatAmount(amount: string): string {
  const parts = amount.trim().split('.')
  if (
    parts.length > 2 ||
    !/^[0-9]{1,12}$/.test(parts[0]) ||
    (parts[1] !== undefined && !/^[0-9]{1,2}$/.test(parts[1]))
  ) {
    throw new Error('Invalid PromptPay amount')
  }
  const whole = parts[0]
  const fraction = (parts[1] ?? '').padEnd(2, '0')
  const satang = BigInt(whole) * 100n + BigInt(fraction)
  if (satang <= 0n) throw new Error('PromptPay amount must be positive')
  return whole + '.' + fraction
}

export function buildPromptPayPayload(phone: string, amount: string): string {
  const mobile = normalizePromptPayPhone(phone)
  const amountValue = formatAmount(amount)
  const mobileIdentifier = '0066' + mobile.slice(1)
  const merchantAccount = tlv('00', 'A000000677010111') + tlv('01', mobileIdentifier)
  const body =
    tlv('00', '01') +
    tlv('01', '12') +
    tlv('29', merchantAccount) +
    tlv('53', '764') +
    tlv('54', amountValue) +
    tlv('58', 'TH')
  const checksumInput = body + '6304'
  return checksumInput + crc16CcittFalse(checksumInput)
}
