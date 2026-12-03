<p align="center"><img src="src/assets/usb-audio-studio.webp" alt="USB Audio Studio mikrofon ve telefon logosu" width="108"></p>

# USB Audio Studio

**[Windows 11 x64 kurucusunu indir](https://github.com/talhababa31/usb-audio-studio/releases/latest/download/USB-Audio-Studio-Windows-x64-Setup.exe)** · [Sürümler ve SHA-256](https://github.com/talhababa31/usb-audio-studio/releases)

## v1.2.0

Samsung cihazların algılanmasıyla ilgili düzeltmeyi içeren ADB (en az 36.0.2) ve scrcpy 3.3.4 kullanılır. **Bağlantı → ADB’yi yeniden başlat**, bu bilgisayardaki ADB sunucusunu paketlenen sürümle yeniden açar. Diğer ADB oturumları bu işlem sırasında kesilir.

Stüdyo ekranındaki USB, Mikrofon ve Çıkış göstergeleri ayrı çalışır. Mikrofon göstergesi ancak telefondan PCM veri geldiğinde yanar. Windows çıkışı açılamazsa uygulama telefon girişini ölçmeye devam eder. Bu durumda seviye göstergesi ham girişi gösterir. Ayarlar menüsünde farklı isimli bir sanal kablonun çalma ucunu elle seçebilirsin. Fiziksel hoparlör seçersen mikrofon sesi hoparlörden çalınır.

Tanı raporu Android sunucusunun son mesajlarını ve Windows ses çıkışlarını da içerir. [Android Platform Tools sürüm notları](https://developer.android.com/tools/releases/platform-tools)

## Neden geliştirdik?

Elindeki Android telefonu, seslendirme yaparken, Discord’da konuşurken veya OBS ile yayın açarken bilgisayar mikrofonu olarak kullanabilmek için geliştirdik. Hedefimiz telefona uygulama kurmadan, veri taşıyan bir USB kablosuyla bağlantı kurmak ve sesi Windows uygulamalarına tek bir girişten vermek.

## Stüdyoda neler var?

- **Stüdyo** telefon modelini, bağlantı durumunu ve Windows’a yönlendirilen gerçek L/R seviyelerini gösterir. Gain, 80/120 Hz low-cut ve mute buradadır.
- **Yenile** açık ses oturumunu yeniden bağlar ve ADB listesini tekrar tarar. Programı kapatman gerekmez.
- **Bağlantı → Windows USB tanısı** ADB’nin son cihaz listesini ve Windows’un gördüğü Samsung, Android, ADB veya MTP aygıtlarını ayrı gösterir. Rapor uygulamada kalır. Birden fazla yetkili USB telefonu bağlıysa kullanacağın telefonu bırak.
- **Ayarlar** animasyonları ve ses ayarlarını hatırlamayı açıp kapatır. Ses ayarlarını sıfırlayabilirsin.

### Galaxy A15 görünmüyorsa

1. **Bağlantı → Windows USB tanısı** ile iki listeye bak. Windows listesinde de cihaz yoksa veri taşıyan bir kablo ve doğrudan PC’nin USB portunu dene.
2. Windows telefonu görüyor, ADB listesi boşsa Samsung Android USB sürücüsünü ve telefonda Geliştirici seçenekleri → USB hata ayıklamayı kontrol et. Samsung’un Otomatik Engelleyici özelliği USB komutlarını kısıtlayabilir. [Samsung USB sürücüsü](https://developer.samsung.com/android-usb-driver) · [Samsung Otomatik Engelleyici](https://www.samsung.com/us/support/answer/ANS10003636/)
3. ADB satırında **unauthorized** varsa telefonu açıp RSA iznini onayla. **offline** varsa kabloyu çıkarıp tak ve **Yenile**’ye bas.
4. Model tanınıyor ama ses çıkmıyorsa uygulamanın VB-CABLE ya da Windows ses biçimi mesajını kontrol et. Discord veya OBS’de giriş **CABLE Output** olmalı.


Windows 11 x64 için Rust / Tauri v2 masaüstü uygulaması. Android 11+ telefonun mikrofonunu USB üzerinden alır. İlk bağlantıda telefonun kilidini açın ve bu bilgisayar için USB hata ayıklama iznini onaylayın. ADB yalnızca fiziksel USB taşıyıcısını seçer. Telefonun mikrofon erişimi açık olmalıdır.

## Windows'ta derleme

1. Visual Studio Build Tools 2022 içinden **Desktop development with C++** ve Windows SDK'yı kurun. Rustup ile kararlı **x86_64-pc-windows-msvc** araç zincirini kurun. Windows'ta Edge WebView2 Runtime bulunmalıdır. Ön yüz doğrudan HTML/CSS/JS kullanır, Node.js gerekmez.
2. ZIP'i çıkarın. README'nin olduğu klasörde PowerShell açıp aşağıdakileri çalıştırın.

~~~powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\prepare.ps1
cargo install tauri-cli --version "^2" --locked
cargo tauri dev
~~~

3. Geliştirme penceresini kapatın. Aynı klasörde üretim paketini oluşturun.

~~~powershell
cargo tauri build
~~~

Kurucu **src-tauri/target/release/bundle/nsis/** altındadır. Başka bir PC'ye bu kurucuyu taşıyın. Kurulu uygulama ADB ve scrcpy dosyalarını kendi kaynak klasöründen açar.

## Dosyalar

~~~text
USBAudio/
  README.md
  tools/prepare.ps1
  src/
    index.html
    studio.css
    studio.js
  src-tauri/
    Cargo.toml
    build.rs
    tauri.conf.json
    icons/{icon.ico,icon.png}
    src/
      main.rs     Tauri yaşam döngüsü, ayarlar, dBFS, sürücü indirme
      bridge.rs   USB algılama, Android sunucusu, tünel, PCM okuma
      audio.rs    Stereo kuyruk, WASAPI çıkışı, gerçek zamanlı gain ve mute
      dsp.rs      İki kanal için bağımsız durumlu biquad high-pass
    resources/    Hazırlık betiğinin doldurduğu klasör
~~~

## Binary'lerin gömülmesi

1. prepare.ps1 resmî scrcpy 3.3.4 Windows x64 arşivini indirir ve sabit SHA-256 değerini doğrular.
2. Betik adb.exe, AdbWinApi.dll, AdbWinUsbApi.dll ve uzantısız scrcpy-server dosyasını src-tauri/resources içine birlikte kopyalar. Masaüstü scrcpy istemcisinin görevini bridge.rs üstlenir.
3. tauri.conf.json içindeki bundle.resources değeri ["resources/"] olarak tanımlıdır. Tauri bu klasörü ve içeriğini NSIS paketine ekler.
4. main.rs çalışma zamanında app.path().resource_dir()?.join("resources") kullanır. DLL'ler adb.exe ile aynı klasörde durur.
5. Android sunucusunun sürümü, sunucuyu başlatan Rust komutundaki 3.3.4 ile eşleşmelidir. Sürüm yükseltirken protokolü, PCM biçimini ve betikteki hash'i birlikte kontrol edin.

## Ses yolu ve iş parçacıkları

**Telefon mikrofonu → scrcpy-server → USB/ADB reverse → Rust PCM okuyucu → stereo kuyruk → high-pass → gain → mute → WASAPI CABLE Input → CABLE Output → Discord/OBS.**

- bridge.rs saniyede bir ADB devices -l ile cihaz listesini sorgular, yetkili USB telefonunu seri numarasıyla seçer. Birden fazla fiziksel cihaz varsa kullanıcıya bildirir. Akış kurulduktan sonra soketten kesintisiz okur. Kopma, Windows çıkış hatası veya veri zaman aşımı oturumu sonlandırır ve yeniden algılamayı başlatır.
- Sunucu geçici JAR olarak /data/local/tmp içine kopyalanır ve Android'in app_process komutuyla çalışır. Paket yöneticisine APK kurulmaz. Sunucu yalnızca sesi açar. Her oturum yerel bir loopback TCP portu ve ayrı bir Android soyut soketi kullanır. Uygulama normal kapanışta kendi tünelini ve geçici dosyayı kaldırmayı dener. Kablo aniden çekilirse dosya kalabilir, sonraki bağlantıda aynı yol kullanılır.
- Ses 48 kHz, 16 bit little-endian, stereo PCM olarak gelir. TCP okumalarının dört baytlık kare sınırlarını bölmesi desteklenir. Android donanımı iki kanala aynı mikrofonu verebilir.
- ArrayQueue en fazla 1.920 stereo kare (40 ms) tutar. Dolunca en eski kare çıkar. WASAPI geri çağrısı 480 kare (10 ms) birikince başlar. Veri biterse sessizlik verir ve yeniden tamponlar. Bunlar uygulamanın tampon süreleridir. Android, USB, Windows ve tüketici uygulamanın tamponları uçtan uca gecikmeye eklenir.
- DSP, WASAPI ses iş parçacığında çalışır. Her kanalın Butterworth filtresi ayrıdır. Trim aralığı −24…+24 dB, gain geçişi yumuşatılmıştır. Mute yalnızca çıkışı susturur, telefondaki yakalama sürer. Gösterge susturma ve tepe kırpma sonrasındaki gerçek L/R tepe seviyelerini yaklaşık 45 ms aralıklarla gösterir. Telefon ekranındaki gösterge de aynı veriyi kullanır.
- Arayüz PCM taşımaz. Ayarlar atomik değişkenlerle aktarılır. Kuyruk boşalması, filtre ve ölçüm ses geri çağrısında tahsis veya mutex gerektirmez.

## İlk kullanım ve kontrol

1. VB-CABLE eksikse **VB-CABLE indir** düğmesine basın. Resmî ZIP varsayılan tarayıcıda indirilir. Tüm dosyaları çıkarın, x64 kurulumunu yönetici olarak çalıştırın ve Windows'u yeniden başlatın.
2. Galaxy A15 üzerinde USB hata ayıklamayı açın. Veri taşıyan Type-C kablosuyla bağlayın, gerekirse **Dosya aktarımı / Android Auto** seçin ve RSA onayını verin. Model adı göründükten sonra **Mikrofon aktif** durumunu bekleyin.
3. Discord giriş aygıtında veya OBS'nin **Ses Girişi Yakalama** kaynağında **CABLE Output (VB-Audio Virtual Cable)** seçin. Uygulama sesi **CABLE Input** aygıtına yazar. Genel Windows seslerini de göndermek istemiyorsanız varsayılan hoparlörünüzü değiştirmeyin.
4. Telefona konuşun. İki göstergede seviyeyi, ardından Mute ile hem göstergenin hem OBS kaydının sessize geçtiğini kontrol edin. Kabloyu çıkarıp tekrar bağladığınızda ses otomatik dönmelidir.
5. CABLE Input devre dışı veya yeniden adlandırılmışsa varsayılan aygıt adını geri verip etkinleştirin. Biçim uyarısında Windows klasik Ses paneli → Çalma → CABLE Input → Özellikler → Gelişmiş altında 2 kanal, 48000 Hz seçin. Telefon görünmüyorsa resources içindeki adb.exe devices -l komutuyla RSA durumunu ve Samsung USB sürücüsünü kontrol edin.

Filtrenin DC bastırma ve kanal izolasyonu testi için proje kökünde hazırlık adımından sonra cargo test --manifest-path src-tauri/Cargo.toml çalıştırın.

## Teknik kaynaklar

- [scrcpy 3.3.4 ve Windows paketi](https://github.com/Genymobile/scrcpy/releases/tag/v3.3.4)
- [scrcpy bağımsız sunucu protokolü](https://github.com/Genymobile/scrcpy/blob/v3.3.4/doc/develop.md)
- [scrcpy mikrofon kaynakları](https://github.com/Genymobile/scrcpy/blob/v3.3.4/doc/audio.md)
- [Tauri kaynak paketleme](https://v2.tauri.app/develop/resources/)
- [VB-CABLE kurulum ve aygıt yönleri](https://vb-audio.com/Cable/)
