$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
function AddSalesKeys($path,$block) {
 $s=[IO.File]::ReadAllText($path,$enc)
 $anchor="    noRecentSales:"
 $pos=$s.IndexOf($anchor)
 if($pos -lt 0){throw "noRecentSales anchor missing in $path"}
 $end=$s.IndexOf([Environment]::NewLine,$pos)
 $s=$s.Insert($end+1,$block)
 [IO.File]::WriteAllText($path,$s,[Text.UTF8Encoding]::new($false))
}
$en=@'
    receiptDetail: 'Receipt details',
    receiptLoadFailed: 'Could not load this receipt.',
    loadingReceipt: 'Loading receipt...',
    printReceipt: 'Print receipt',
    businessNameUnavailable: 'Business identity snapshot unavailable',
    taxId: 'Tax ID',
    branch: 'Branch',
    cashier: 'Cashier',
    product: 'Product',
    amount: 'Amount',
    subtotal: 'Subtotal',
    vatNotCharged: 'VAT was not charged. This receipt is not a tax invoice.',
    adjustments: 'Voids and refunds',
    thankYou: 'Thank you for your purchase',
    refundItems: 'Return items / refund',
    voidSale: 'Void entire sale',
    refundMethod: 'Refund method',
    adjustmentReason: 'Reason (10-500 characters)',
    confirmAdjustment: 'Confirm adjustment',
    adjustmentSaved: 'Sale adjustment recorded. Original sale and receipt remain unchanged.',
    adjustmentConflict: 'This sale has already been adjusted or the requested quantity/value is no longer available.',
    adjustmentFailed: 'Could not record the sale adjustment.',
    refundQuantityRequired: 'Enter a return quantity for at least one item.',
    returnQuantity: 'Return quantity for {{product}}',
    sold: 'Sold',
    adjustmentTypes: { void: 'Void', refund: 'Refund' },
    statuses: { posted: 'Completed', void: 'Voided', refunded: 'Fully refunded', partially_refunded: 'Partially refunded' },
'@
$th=@'
    receiptDetail: 'รายละเอียดใบเสร็จ',
    receiptLoadFailed: 'ไม่สามารถโหลดใบเสร็จนี้ได้',
    loadingReceipt: 'กำลังโหลดใบเสร็จ...',
    printReceipt: 'พิมพ์ใบเสร็จ',
    businessNameUnavailable: 'ไม่มีข้อมูลชื่อกิจการ ณ วันที่ขาย',
    taxId: 'เลขประจำตัวผู้เสียภาษี',
    branch: 'สาขา',
    cashier: 'พนักงานขาย',
    product: 'สินค้า',
    amount: 'จำนวนเงิน',
    subtotal: 'ยอดก่อนภาษี',
    vatNotCharged: 'ไม่มีการเรียกเก็บ VAT ใบเสร็จนี้ไม่ใช่ใบกำกับภาษี',
    adjustments: 'รายการยกเลิกและคืนเงิน',
    thankYou: 'ขอบคุณที่ใช้บริการ',
    refundItems: 'คืนสินค้า / คืนเงิน',
    voidSale: 'ยกเลิกการขายทั้งหมด',
    refundMethod: 'ช่องทางคืนเงิน',
    adjustmentReason: 'เหตุผล (10-500 ตัวอักษร)',
    confirmAdjustment: 'ยืนยันการปรับปรุงรายการ',
    adjustmentSaved: 'บันทึกรายการปรับปรุงแล้ว โดยไม่แก้ไขรายการขายและใบเสร็จเดิม',
    adjustmentConflict: 'รายการขายนี้ถูกปรับปรุงไปแล้ว หรือจำนวน/มูลค่าที่ต้องการคืนไม่สามารถทำรายการได้',
    adjustmentFailed: 'ไม่สามารถบันทึกรายการปรับปรุงได้',
    refundQuantityRequired: 'กรุณาระบุจำนวนสินค้าที่ต้องการคืนอย่างน้อยหนึ่งรายการ',
    returnQuantity: 'จำนวนที่คืนสำหรับ {{product}}',
    sold: 'ขายแล้ว',
    adjustmentTypes: { void: 'ยกเลิก', refund: 'คืนเงิน' },
    statuses: { posted: 'ขายสำเร็จ', void: 'ยกเลิกแล้ว', refunded: 'คืนสินค้าครบแล้ว', partially_refunded: 'คืนสินค้าบางส่วน' },
'@
AddSalesKeys 'frontend/src/i18n/locales/en.ts' $en
AddSalesKeys 'frontend/src/i18n/locales/th.ts' $th
