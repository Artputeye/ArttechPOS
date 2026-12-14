$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$nl=[Environment]::NewLine
$enPath='frontend/src/i18n/locales/en.ts'
$thPath='frontend/src/i18n/locales/th.ts'
$en=[IO.File]::ReadAllText($enPath,$enc)
$th=[IO.File]::ReadAllText($thPath,$enc)
$enBlock=@'
  tax: {
    eyebrow: 'TAX SETTINGS',
    title: 'Tax registration',
    description: 'Maintain the effective VAT registration status. Every change is versioned and audited.',
    loading: 'Loading tax settings...',
    loadFailed: 'Could not load tax settings.',
    saveFailed: 'Could not save tax settings.',
    invalid: 'Choose a valid VAT status and provide an audit reason of at least 10 characters.',
    currentStatus: 'Current effective status',
    version: 'Configuration version {{version}}',
    registrationStatus: 'VAT registration status',
    statuses: { not_registered: 'Not VAT registered', registered: 'VAT registered' },
    calculationMode: 'Tax calculation mode',
    modes: { not_applicable: 'Not applicable', vat_inclusive: 'VAT inclusive', vat_exclusive: 'VAT exclusive' },
    reason: 'Reason for change',
    reasonPlaceholder: 'Describe the official registration change and supporting reference.',
    important: 'Changes take effect immediately and cannot be backdated or scheduled. When VAT registration is activated, checkout is blocked until the VAT calculation and tax-document workflow is implemented.',
    saving: 'Saving...',
    save: 'Save new version',
    saved: 'Tax configuration version saved.',
  },
'@
$thBlock=@'
  tax: {
    eyebrow: 'การตั้งค่าภาษี',
    title: 'สถานะการจดทะเบียนภาษี',
    description: 'จัดการสถานะ VAT ที่มีผลใช้งาน โดยทุกการเปลี่ยนแปลงจะสร้างเวอร์ชันใหม่และบันทึก Audit Log',
    loading: 'กำลังโหลดการตั้งค่าภาษี...',
    loadFailed: 'ไม่สามารถโหลดการตั้งค่าภาษีได้',
    saveFailed: 'ไม่สามารถบันทึกการตั้งค่าภาษีได้',
    invalid: 'กรุณาเลือกสถานะ VAT ให้ถูกต้องและระบุเหตุผลอย่างน้อย 10 ตัวอักษร',
    currentStatus: 'สถานะที่มีผลใช้งานปัจจุบัน',
    version: 'เวอร์ชันการตั้งค่า {{version}}',
    registrationStatus: 'สถานะการจดทะเบียน VAT',
    statuses: { not_registered: 'ยังไม่จดทะเบียน VAT', registered: 'จดทะเบียน VAT แล้ว' },
    calculationMode: 'รูปแบบการคำนวณภาษี',
    modes: { not_applicable: 'ไม่เกี่ยวข้อง', vat_inclusive: 'รวม VAT ในราคา', vat_exclusive: 'คิด VAT เพิ่มจากราคา' },
    reason: 'เหตุผลในการเปลี่ยนแปลง',
    reasonPlaceholder: 'ระบุเหตุผลและเอกสารอ้างอิงการจดทะเบียนที่เกี่ยวข้อง',
    important: 'การเปลี่ยนแปลงมีผลทันที ไม่สามารถกำหนดวันย้อนหลังหรือกำหนดล่วงหน้าได้ หากเปิดสถานะจดทะเบียน VAT ระบบจะระงับการขายจนกว่าจะพัฒนาระบบคำนวณ VAT และเอกสารภาษีครบถ้วน',
    saving: 'กำลังบันทึก...',
    save: 'บันทึกเป็นเวอร์ชันใหม่',
    saved: 'บันทึกการตั้งค่าภาษีเวอร์ชันใหม่แล้ว',
  },
'@
if(-not $en.Contains('  tax: {')) {
 $anchor='  users: {'
 if(-not $en.Contains($anchor)){throw 'English locale insertion anchor missing'}
 $en=$en.Replace($anchor,$enBlock+$nl+$anchor)
 [IO.File]::WriteAllText($enPath,$en,[Text.UTF8Encoding]::new($false))
}
if(-not $th.Contains('  tax: {')) {
 $anchor='  users: {'
 if(-not $th.Contains($anchor)){throw 'Thai locale insertion anchor missing'}
 $th=$th.Replace($anchor,$thBlock+$nl+$anchor)
 [IO.File]::WriteAllText($thPath,$th,[Text.UTF8Encoding]::new($false))
}
