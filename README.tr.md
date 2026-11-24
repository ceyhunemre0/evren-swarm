# Evren Swarm

EVREN `deepseek-v4.1-flash` modeliyle (`https://evren-llmapi.ssyz.org.tr/v1`) bağımsız Codex CLI worker'larını çalıştıran yerel STDIO MCP sunucusu. GPT yöneticisinin sağlayıcısını değiştirmez. GLM seçimi ve otomatik model yönlendirme yoktur.

## Kurulum

EVREN anahtarını ekranda ve terminal geçmişinde göstermeden girin:

```sh
read -s EVREN_API_KEY
export EVREN_API_KEY
test -n "$EVREN_API_KEY" && echo 'EVREN_API_KEY tanımlı'
```

Gizli girişte anahtarı yapıştırıp Enter'a basın. Bu değişken yalnız mevcut terminal oturumunda geçerlidir. Codex'i bu değişkenin bulunduğu ortamdan başlatın; ayrı açılan masaüstü uygulaması değişkeni devralmayabilir. Anahtarı `codex mcp add --env` içine, komut argümanına veya proje dosyasına koymayın.

Rust stable, Codex CLI, macOS veya Linux ve ortamda `EVREN_API_KEY` gerekir.

```sh
cd ~/Desktop/codes/evren-swarm
cargo build --release
./target/release/evren-swarm --workspace-root "$PWD" doctor
```

`doctor` CLI ve model listesini kontrol eder; gerçek yanıt üretimini tek başına kanıtlamaz. Bu Mac'te SDK linker hatası görülürse, kurulu olması şartıyla Cargo komutlarının başına `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` ekleyin.

## Codex'e ekleme

npm başlatıcısı bu depoda hazır, henüz yayımlanmadı. Node.js 18+, Rust stable ve Codex CLI gerekir. İlk kullanımda Rust binary'sini derler. Yerel paketi denemek için `npm pack` çalıştırın, ardından:

```sh
npx --yes --package ./evren-swarm-0.1.0.tgz evren-swarm --version
```

Yayımlandıktan sonra projelerde MCP kaydı:

```sh
codex mcp add evren-swarm -- npx --yes --package evren-swarm@0.1.0 evren-swarm --workspace-root "/ABSOLUTE/WORKSPACE/ROOT" serve
```

Yayımlanana kadar `evren-swarm@0.1.0` yerine yerel `.tgz` dosyasının mutlak yolunu kullanın. Bu Mac'te ilk derleme için başlatan ortamda `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` ayarı gerekir. API anahtarını MCP komutuna koymayın.

`/ABSOLUTE/WORKSPACE/ROOT` yerine worker'ların erişebileceği mutlak dizini yazın:

```sh
codex mcp add evren-swarm -- \
  "$PWD/target/release/evren-swarm" \
  --workspace-root "/ABSOLUTE/WORKSPACE/ROOT" serve
```

Codex'i yeniden açın. MCP sürecinin `EVREN_API_KEY` değişkenini devralması gerekir. Anahtarı argümanlara, `--env` değerine, depoya veya loglara koymayın. `init` varsayılan olarak dry-run yapar; `init --apply` düzenlenmesi gereken örnek bir kök yazar.

Codex yöneticisine şunu söyleyin: “`evren-swarm` ile üç salt okunur worker başlat. Her birine farklı kısa görev ver. `worker_status` ile bekle ve `worker_result` ile sonuçları getir.” Araçlar: `spawn_worker`, `list_workers`, `worker_status`, `worker_result`, `cancel_worker`.

Varsayılan mod `read_only`. Açıkça seçilen `worktree` modu temiz Git deposu ister. Ayrık worktree görev bitince korunur; değişiklikleri elle inceleyin. Sınırlar: 3 çalışan, 16 bekleyen, 128 saklanan sonuç, 300 saniye varsayılan ve 1800 saniye azami timeout, 32 KiB görev, 1 MiB çıktı. Sunucu kapanınca bellek durumu kaybolur.

## Doğrulama

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Gerçek MCP denemesinde üç EVREN worker'ı `OK` döndürdü. Sahte Codex testleri iptal, kuyruk kapasitesi ve timeout'u kapsıyor. FIFO, workspace ve kapanışın bütün uç durumları henüz test edilmedi.
