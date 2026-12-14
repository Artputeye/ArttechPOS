$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/tax.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$old='Router::new().route("/", get(get_current).post(create_version))'
$new='Router::new().route("/current", get(get_current)).route("/", post(create_version))'
if(-not $s.Contains($old)){throw 'Tax router definition not found'}
$s=$s.Replace($old,$new)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='frontend/src/features/tax/api.ts'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace("fetch('/api/v1/tax/', {","fetch('/api/v1/tax' + (method === 'GET' ? '/current' : '/'), {")
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='backend/src/app/integration_tests.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace('"/api/v1/tax/"','"/api/v1/tax/current"')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
