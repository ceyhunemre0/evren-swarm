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
./target/release/evren-swarm doctor
```

`doctor` CLI ve model listesini kontrol eder; gerçek yanıt üretimini tek başına kanıtlamaz. Bu Mac'te SDK linker hatası görülürse, kurulu olması şartıyla Cargo komutlarının başına `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` ekleyin.

## Codex'e ekleme

npm başlatıcısı bu depoda hazır, henüz yayımlanmadı. Node.js 18+, Rust stable ve Codex CLI gerekir. İlk kullanımda Rust binary'sini derler. Yerel paketi denemek için `npm pack` çalıştırın, ardından:

```sh
npx --yes --package ./evren-swarm-0.1.0.tgz evren-swarm --version
```

Yayımlandıktan sonra projelerde MCP kaydı:

```sh
codex mcp add evren-swarm -- npx --yes --package evren-swarm@0.1.0 evren-swarm serve
```

Yayımlanana kadar `evren-swarm@0.1.0` yerine yerel `.tgz` dosyasının mutlak yolunu kullanın. Codex MCP sürecini etkin proje dizininde başlatmalıdır; başka yerde başlatan istemciler araçla proje seçemez. Bu Mac'te ilk derleme için başlatan ortamda `SDKROOT=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` ayarı gerekir. API anahtarını MCP komutuna koymayın.

Yerel binary için:

```sh
codex mcp add evren-swarm -- \
  "$PWD/target/release/evren-swarm" \
  serve
```

`~/.codex/config.toml` içindeki `[mcp_servers.evren-swarm]` bölümüne `env_vars = ["EVREN_API_KEY"]` ekleyin. Bu yalnız değişken adını aktarır; anahtar değerini kaydetmez. Codex'i yeniden açın ve sürecinde bu değişkenin bulunduğundan emin olun. Anahtarı argümanlara, `--env` değerine, depoya veya loglara koymayın. `init` varsayılan olarak dry-run yapar; `init --apply` yerel binary'yi bu `env_vars` ayarıyla kaydeder. Worker yalnız MCP sürecinin açıldığı dizinde çalışır; araç çağrısıyla başka dizin seçilemez.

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

### Worker çalışma kuralları

Kullanıcı istediği sonucu tarif eder; özel bir verimlilik promptu yazması gerekmez. Başlatıcı, gerekli dosyaları inceleme, isteğe bağlı ayrıntılardan önce ana teslimatı oluşturma, ilgili kontrolleri çalıştırma ve engelleri/eksikleri bildirme talimatlarını otomatik ekler. Varsayılan salt okunurdur; yazma için açıkça worktree modu gerekir. Bu talimatlar model davranışını yönlendirir; tamamlanma garantisi değildir. CLI başarılı çıkış yapsa bile `turn.failed` olayı başarısızlık olarak raporlanır.

### Worker sonucunu bekleme

`spawn_worker` sonrasında `worker_id` ile `wait_worker` çağırın. `timeout_seconds` varsayılan 30, en fazla 1800 saniyedir. Worker tamamlandığında hata ve iptal dahil terminal sonucu döner. `value: null` yalnızca bekleme süresinin dolduğunu belirtir; worker çalışmaya devam eder. Gerekirse tekrar bekleyin. Bekleme süresini MCP istemcisinin çağrı sınırının altında tutun. Güncellemeden sonra yeni aracın görünmesi için MCP bağlantısını yeniden başlatın.
