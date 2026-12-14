$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/tax.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$old=@'
    let effective_at=input.effective_at.unwrap_or_else(Utc::now);
    if effective_at < Utc::now() {
        return Err(ApiError::response(StatusCode::UNPROCESSABLE_ENTITY,"retroactive_tax_change_forbidden","Tax registration changes cannot be backdated. Use the actual effective date going forward."));
    }
'@
$new=@'
    let effective_at=input.effective_at.unwrap_or_else(Utc::now);
    let now=Utc::now();
    if effective_at < now || effective_at > now + chrono::Duration::minutes(1) {
        return Err(ApiError::response(StatusCode::UNPROCESSABLE_ENTITY,"retroactive_tax_change_forbidden","Tax registration changes take effect immediately and cannot be backdated or scheduled."));
    }
'@
if(-not $s.Contains($old)){throw 'tax effective date block not found'}
$s=$s.Replace($old,$new)
$old=@'
    let (version,_,_,previous_effective)=current.map(|(v,s,m,e)|(v+1,s,m,e)).unwrap_or((1,String::new(),String::new(),DateTime::<Utc>::MIN_UTC));
    if effective_at < previous_effective {
        return Err(ApiError::response(StatusCode::UNPROCESSABLE_ENTITY,"tax_effective_date_order","A new tax configuration must not precede the previous configuration"));
    }
'@
$new=@'
    let version=if let Some((current_version,_,_,previous_effective))=current {
        if effective_at < previous_effective {
            return Err(ApiError::response(StatusCode::UNPROCESSABLE_ENTITY,"tax_effective_date_order","A new tax configuration must not precede the previous configuration"));
        }
        current_version+1
    } else { 1 };
'@
if(-not $s.Contains($old)){throw 'tax version block not found'}
$s=$s.Replace($old,$new)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='backend/src/app/sales_adjustments.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace('let (already,remaining,base,refund):(String,bool,String,String)=sqlx::query_as(','let (_already,remaining,base,refund):(String,bool,String,String)=sqlx::query_as(')
$s=$s.Replace('        let _=already;'+[Environment]::NewLine,'')
$old='    if status!="posted" { return Err(ApiError::response(StatusCode::CONFLICT,"sale_not_refundable","This sale is not eligible for refund")); }'
$new='    let has_void:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pos_sale_adjustment WHERE sale_id=$1 AND adjustment_type=''void'')").bind(sale_id).fetch_one(&mut *tx).await.map_err(|_|ApiError::internal())?;'+[Environment]::NewLine+'    if status!="posted" || has_void { return Err(ApiError::response(StatusCode::CONFLICT,"sale_not_refundable","This sale is not eligible for refund")); }'
if(-not $s.Contains($old)){throw 'refund status guard not found'}
$s=$s.Replace($old,$new)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
