$p='backend/src/app/tax.rs'
$s=[IO.File]::ReadAllText($p,[Text.Encoding]::UTF8)
$s=$s.Replace('routing::get,','routing::{get, post},')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
