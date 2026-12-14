$p='backend/src/app/integration_tests.rs'
$s=[IO.File]::ReadAllText($p,[Text.Encoding]::UTF8)
$s=$s.Replace("entered_unit_code='btl'","upper(entered_unit_code)='BTL'")
$s=$s.Replace("entered_unit_code='case'","upper(entered_unit_code)='CASE'")
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
