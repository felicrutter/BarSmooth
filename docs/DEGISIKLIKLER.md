# BarSmooth'un Smooth'tan farkı

`CHANGELOG.md` asıl Smooth'undur ve her sürümde değişir; çakışmasın diye bizimkiler burada durur.

## v0.7.2-bar.2

Düzeltildi:

- Kapsül çubuğun ucundayken "İyi günler" paneli, yüzen paneller açıksa ekranın ortasında açılıyordu (Smooth 0.7.2 ile
  gelen yeni kural bizimkini eziyordu). Yine kapsülün üstünde, tıklanan yerde açılır.

## v0.7.2-bar.1

Smooth 0.7.2 ile birleşti. Smooth bu sürümde 160'tan fazla hata düzeltti.

Smooth'un kendisi yaptığı için bizimkiler kaldırıldı, yerine Smooth'unki kullanılıyor:

- Windows'un ayrı tuttuğu VPN bağlantılarını listeleyip bağlamak.
- Smooth yönetici olarak çalışsa da açtığı programların yönetici haklarını almaması. Bizim fazladan bir korumamız kaldı:
  yönetici olarak çalışırken bir dosyayı "düzenle" komutuyla açmıyoruz.
- Yeniden başlatmadan sonra uygulamaların yalnızca Windows'ta öyle ayarlıysa açılması.
- Başka bir program Alt ya da Win tuşunu tuttuğunda Alt+Tab'ın ve Başlat'ın iki kez açılmaması.
- Ekran kartı aygıtı bozulunca yeniden kurulması.
- Tepsi simgelerini Explorer'a yeniden sormak (yalnızca mesaj alan pencereler dahil).
- Ekran boyutunda ama görünmeyen bir pencerenin tam ekran sayılmaması.
- Siyah beyaz tepsi simgelerini çizmek. Smooth'unkinde simgenin arka planı tersine çeviren noktaları beyaz değil saydam
  çizilir; bizim bunu denetleyen testimiz de özelliğimizle birlikte kaldırıldı.

Bizde kalan ve Smooth'un yeni koduna uyarlananlar:

- Explorer'ın yeniden eklediği ama gizli sandığı tepsi simgeleri görünür.
- Dock, tamamen saydam ya da sıfır boyuta kırpılmış pencereleri açık pencere saymaz.
- Dock'ta tek tıklama, her zaman üstte duran bir pencere varken de uygulamanın ilk penceresini öne getirir.

## v0.7.1-bar.24

Düzeltildi:

- Müzik ya da video değiştikçe kapsül başlığın uzunluğuna göre daralıp genişliyor, dock da her seferinde kayıyordu.
  Artık her şarkı ve video aynı genişliği kaplar; sığmayan başlık kayarak akar.

## v0.7.1-bar.23

Eklendi:

- Çubuğun sağ tık menüsünde "BarSmooth'u yeniden başlat" var. Çubuk bir şekilde bozulursa programın nerede olduğunu
  bilmeden yeniden başlatılabilir.

Düzeltildi:

- Tam ekran bir oyundan çıkınca çubuk yarım değişmiş kalabiliyordu: simgeler ezik, yazılar üst üste. Artık oyundan
  çıktıktan bir buçuk saniye sonra çubuk baştan kurulur. O sırada bir panel ya da menü açıksa biraz sonra kurulur.
- Hız testi dört bağlantıyla aynı anda ölçer; tek bağlantı hızlı bir hattı dolduramıyordu. İndirme ve yükleme sekizer
  saniye sürer, ilk iki saniye sayılmaz. Cloudflare büyük istekleri geri çevirirse istekler küçülür, yine de çevirirse o
  ana kadar ölçülen gösterilir ve öbür yön yine ölçülür.

## v0.7.1-bar.22

Düzeltildi:

- Kapsüldeki bildirim artık kendi metnine göre büyüyüp küçülmez: altındakinin (örneğin müziğin) genişliğinde kalır, boş
  kapsülde ise hep aynı genişlikte açılır. Dock ve diğer adalar yerinden kaymaz. Bildirime tıklayınca tamamı açılır.
- Hız testi Cloudflare'in kendi testi gibi ölçer: indirme ve yükleme küçükten büyüğe sırayla ilerler, sonuç hızlı
  ölçümlerin %90'lık diliminden çıkar, yükleme süresi ve gecikme sunucunun bildirdiği süreyle düzeltilir. Önceki
  sürüm hızı düşük gösteriyordu.

## v0.7.1-bar.21

Eklendi:

- Birden fazla ekran bağlıyken hızlı ayarlardaki parlaklık kaydırıcısının yanında bir ekran düğmesi var. Açılan panelde
  her ekranın kendi adıyla ayrı bir parlaklık kaydırıcısı bulunur. "Tüm ekranları birlikte değiştir" açıkken herhangi
  bir kaydırıcı bütün ekranları aynı değere getirir.

## v0.7.1-bar.20

Düzeltildi:

- Dock'ta bir uygulamaya tek tıklama artık onun ilk açılan penceresini öne getirir. Her zaman üstte duran bir penceresi
  (örneğin Firefox'un görüntü içinde görüntü videosu) varken önceden tıklama o pencereye gidiyor, tarayıcının kendisi
  ancak ikinci tıklamada geliyordu.

## v0.7.1-bar.19

Eklendi:

- Ağ simgesine sağ tıklayınca açılan menüde "Hız testi" var. Çubuğun üstünde küçük, ayrı bir pencere açar; dock yerinde
  kalır. Başlat'a basınca gecikmeyi, indirme ve yükleme hızını Cloudflare'in hız testiyle ölçer. Yalnızca başlatılınca
  çalışır ve her an durdurulabilir.

Düzeltildi:

- Dock'ta bir uygulamaya tıklarken Windows'un o an önde tuttuğu pencereye bakılır. Önceden önde olan pencere geç
  öğrenildiğinde ilk tıklama uygulamanın penceresini küçültebiliyor, ancak ikinci tıklama getiriyordu.

## v0.7.1-bar.18

Eklendi:

- Ağ simgesine sağ tıklayınca Windows'taki gibi bir menü açılır: Ağ ayarları, Wi-Fi, VPN, Ağ Bağlantıları ve Uçak modu. Ses
  simgesine sağ tıklayınca da Ses ayarları, Ses düzeyi karıştırıcısı ve Sesi kapat/aç gelir. Saatte ve diğer yerlerde yine
  çubuğun menüsü açılır.

## v0.7.1-bar.17

Değişti:

- Dock'ta bir uygulamanın pencere önizlemeleri artık açıldıkları sırayla dizilir: ilk açılan pencere hep solda durur,
  sonradan açılanlar sağa eklenir. Hangi pencerenin kullanıldığı sırayı değiştirmez.

Düzeltildi:

- **Windows bildirimlerini gizle** açıkken Windows'un bildirim kutusu nadiren kapsüldeki bildirimle birlikte çıkmaz. Bildirim geç
  okunduğunda geri getirilen kutu yeniden gizlenir; kutu bildirimden birkaç saniye sonra gelse de gizli kalır.

## v0.7.1-bar.16

Düzeltildi:

- Ses, parlaklık ya da klavye değişirken bildirim gelince kapsül artık bildirimi silip eski tam ses görünümüne geçmez. Yer
  varsa bildirimin yazısı kısalır ve değişiklik yanında görünür; yoksa bildirim olduğu gibi kalır.

## v0.7.1-bar.15

Düzeltildi:

- Fare müzik kapsülünün üstündeyken (çalma düğmeleri açıkken) ses, parlaklık ya da klavye değişince kapsül artık müziği bırakıp
  yalnızca sesi göstermez. Önce şarkı adı, sonra önceki/sonraki düğmeleri yer açar; kapak ve oynat düğmesi kalır.

## v0.7.1-bar.14

Düzeltildi:

- **Kapsülün içinde** gösterilen değişiklik (ses, parlaklık, klavye) kısa adlı bir şarkı çalarken müziği tümden silmez. Yer
  yetmezse önce şarkı adı, sonra dalga simgesi gizlenir; kapak resmi kalır ve kapsülün boyu değişmez.

## v0.7.1-bar.13

Düzeltildi:

- **Değişiklikler nerede görünsün** › **Kapsülün solunda** / **sağında**: kapsülün o yanında barın çizgisinde yer yoksa (yanında
  başka bir ada varsa ya da ekran orada bitiyorsa) panel artık barın üstüne kalkmaz, öbür tarafa da geçmez. Değişiklik kapsülün
  içinde, seçilen uçta görünür.
- **Kapsülün içinde, solda** / **sağda**: kapsül büyüyecek yer bulamayınca artık müziğin yerine sesi göstermez. Şarkı adı kısalır,
  ses kapsülün içinde seçilen uçta görünür; kapsül de, öbür adalar da yerinden kımıldamaz. Şarkı adı yeterince kısalamıyorsa kapsül
  sesi eskisi gibi kendi genişliğinde gösterir.

## v0.7.1-bar.12

Yeni:

- Sürümler artık bir kurulum programıyla da gelir: `BarSmooth-Setup-<sürüm>.exe`. BarSmooth'u yönetici izni istemeden kurar ve
  başlatır; kurulu olanın üstünde onu günceller. `smooth.exe` de eskisi gibi yayımlanır; program kendini onunla günceller.

Değişen:

- Program artık her yerde kendi adıyla, **BarSmooth** olarak görünür: karşılama ekranı, ayarların başlığı ve *Hakkında* bölümü,
  güncelleme paneli, bildirimler, arama sonuçları, Başlat düğmesi seçimi, ileti kutuları, Görev Yöneticisi ve bütün dillerdeki metinler
  ("BarSmooth'u yükle", "BarSmooth hâlâ çalışıyor" gibi). *Yüklü uygulamalar*'daki girişin adı da BarSmooth olur, Başlat menüsündeki
  kısayol `BarSmooth.lnk` adını alır. Güncellemeyle gelenlerde de öyle: güncellemeden sonra giriş yeni adı alır, yeni kısayol yazılır,
  eski `Smooth.lnk` yalnızca bu yüklü kopyayı açıyorsa silinir. Kaldırma iki kısayolu da siler.
- İçeride ad Smooth kalır, ayarlar, güncellemeler ve Windows ile başlama kaybolmasın diye: `%LOCALAPPDATA%\Smooth` veri klasörü,
  `Programs\Smooth\smooth.exe`, kayıt defterindeki `Run` ve *Yüklü uygulamalar* anahtarları, oturum açma görevi, pencere sınıfları,
  `--version` çıktısı (`Smooth X.Y.Z-bar.N`, eski kopyaların güncelleyicisi buna bakar) ve dosya adları.

Düzeltildi:

- **Değişiklikler nerede görünsün** › **Kapsülün solunda** / **sağında**: kapsülün iki yanında başka adalar olunca hep kapsülün
  üstüne düşüyor, sol ile sağ aynı görünüyordu. Artık barın çizgisinde yer yoksa barın hemen üstünde, seçilen tarafta açılır.
  Yalnız ekran o tarafta bitiyorsa öbür tarafa geçer.
- **Kapsülün içinde, solda** / **sağda**: kapsül ortadaki satırdayken her ses tuşunda bütün satır (uygulamalar dahil) kayıyordu.
  Artık hiçbir ada kımıldamaz; kapsül büyüyecek yer bulamazsa sesi kendi genişliğinde kendisi gösterir.

## v0.7.1-bar.11

Yeni:

- *Ayarlar › Adalar › Kapsül* bölümünde, Küçük değişiklikler'in altında **Değişiklikler kapsülün yanında** anahtarının yerine bir
  seçim geldi: **Değişiklikler nerede görünsün**. Ses düzeyi, parlaklık, Caps Lock / Num Lock, klavye dili ve ses çıkışı değişince
  bunun nerede görüneceğini seçer:
  - **Kapsülde** (varsayılan): kapsül, o an gösterdiğinin yerine değişikliği gösterir; önceden olduğu gibi.
  - **Kapsülün içinde, solda** veya **sağda**: müzik yerinde kalır, kapsül o uçta kısa bir parça kadar genişler. Parçada simge, ince
    bir düzey çubuğu ve değer (ör. %62, Ses kapalı, Açık / Kapalı, klavye dili, ses çıkışının adı) görünür; müzikten ince bir çizgiyle
    ayrılır ve süre bitince kapsül eski boyuna döner. Çubuğun ucundaki kapsül yer yoksa genişlemez, değişikliği kendisi gösterir;
    hiçbir ada yerinden oynamaz. Dikey çubukta parça kapsülün yanında küçük bir panelde görünür.
  - **Kapsülün solunda** veya **sağında**: kapsülle aynı yükseklikte, onun 8 piksel yanında küçük ayrı bir panel. Seçilen tarafta ekranın
    kenarı ya da başka bir ada varsa öbür tarafa, iki tarafta da yer yoksa kapsülün üstüne geçer. Dikey çubukta kapsülün önünde
    veya arkasında durur.
  - **Kapsülün üstünde**: önceki "Değişiklikler kapsülün yanında" paneli. Bu anahtarı açmış olanlarda seçim kendiliğinden bu olur.
  - **Ortada, Windows'taki gibi**: kullanılan ekranın ortasında, çubuğun hemen üstünde (üst çubukta altında, dikey çubukta yanında).

  Değişiklik yalnızca kullanılan ekranda görünür, tıklamaları altındakine bırakır, açık panelleri kapatmaz ve ayarlar penceresinin
  üstünde kalır. Oyunda görünmez, tam ekranda yalnızca ses düzeyi ve parlaklık görünür, kilit ekranında hiçbir şey görünmez.

## v0.7.1-bar.10

Yeni:

- *Ayarlar › Adalar › Kapsül* bölümünde, Küçük değişiklikler'in altında yeni bir anahtar: **Değişiklikler kapsülün yanında**.
  Açıkken ses düzeyi, parlaklık, Caps Lock / Num Lock, klavye dili veya ses çıkışı değişince kapsül müziği (ya da o an ne
  gösteriyorsa onu) göstermeye devam eder ve genişliği değişmez; değişiklik kapsülün hemen yanındaki küçük ayrı bir panelde kısa
  süre görünür, sonra kendiliğinden kaybolur. Panel yalnızca kullanılan ekranda çıkar, tıklamaları altındakine bırakır ve açık
  panelleri kapatmaz. Varsayılan olarak kapalıdır.
- Ayarlar artık diğer uygulamalar gibi kendi penceresinde açılır. Sağ üstte Windows 11'deki gibi simge durumuna küçültme, ekranı
  kaplama ve kapatma düğmeleri vardır; Alt+Boşluk ve başlığa sağ tıklama Windows'un pencere menüsünü açar. Başlığa çift tıklamak,
  Win+ok tuşları, kenara sürükleyip yerleştirme ve ekranı kapla düğmesinin üstünde açılan yerleşim seçenekleri Windows'taki gibi
  çalışır. Pencere Alt+Tab'da ve Win+Tab'da görünür, ekranlar arasında sürüklenebilir; her ekrandaki yeri ve ekranı kaplayıp
  kaplamadığı hatırlanır.
- Ayarlar açıkken çubukta dişli simgesiyle kendi "Ayarlar" girdisi olur. Tıklamak pencereyi öne getirir, küçültür ya da geri açar;
  önizlemesi ve "Pencereyi kapat" menüsü vardır.
- Ayarlar yanlışlıkla kapanmaz: yalnızca kapatma düğmesi, Alt+F4, çubuktaki "Pencereyi kapat" ve pencere menüsündeki "Kapat" kapatır.
  Esc artık pencereyi kapatmaz, yalnızca aramayı bitirir veya açık menüyü kapatır. Dosya seçme penceresi, bir bağlantı, video ya da
  oyun ayarları artık kapatmaz; ayarları yeniden açmak (ayar düğmesi, tepsi, arama) pencereyi istenen sayfada öne getirir.

## v0.7.1-bar.9

Düzeltilen:

- Birden çok ekranda, bir ekranın çubuğundan ya da o ekranda açılan Başlat'tan veya aramadan başlatılan uygulama artık o ekranda
  açılır; çubuktaki simgesine bırakılan dosyalar da öyle. Önceden açık pencereler, tam ekran pencereler, oyunlar ve yönetici olarak
  çalışan programlar yerinde kalır. Yeni pencere elle başka ekrana taşınırsa orada kalır.
- Bir Store uygulamasından (ör. yeni Outlook) başlatılan programlar artık o uygulama sayılmaz. Outlook'tan açılan BarFiles'ın
  pencereleri ve onun açtığı Excel çalışma kitabı kendi simgelerinde görünür; Outlook simgesinin pencere sayısında ve listesinde
  yalnızca Outlook'un kendi pencereleri kalır.

## v0.7.1-bar.8

Yeni:

- BarSmooth artık açık: kaynak kodu ve sürümleri [felicrutter/BarSmooth](https://github.com/felicrutter/BarSmooth) deposunda.
- Program yeni sürümleri kendisi bulur ve bu depodan alır. *Ayarlar › Hakkında* bölümünden bakılır; kendiliğinden bakması orada
  kapatılabilir. Tıklanmadan hiçbir şey kurulmaz.
- Sürüm numarası her yerde BarSmooth'un kendi numarasıyla görünür (ör. 0.7.1-bar.8).

## v0.7.1-bar.7

Yeni:

- Ayarlar penceresi kenarından veya köşesinden tutulup küçültülebilir ve büyütülebilir. Son boyutu hatırlanır; kenara çift tıklamak
  ilk boyutuna döndürür. Pencere daralınca soldaki menü yalnızca simge olur.

## v0.7.1-bar.6

Yeni:

- Çubuktaki bir bölüm başka bir bölümün üstüne bırakılınca ikisi tek kapsül olur; bırakmadan önce hedefin çevresinde çizgi çıkar.
  Birleşik kapsül sürüklenince bütün olarak taşınır. Bir parçayı ayırmak için üstünde kısa bir an basılı tutup sürüklemek yeter.
- Uçtaki hapla birleşen bölümler, hapın yazısı değişince yerinden oynamaz.

## v0.7.1-bar.5

Yeni:

- Ayarlar › Başlat ve arama › *Web sonuçlarını göster*: kapatılınca aramada web önerisi ve “yt”, “gh” gibi site kısayolları çıkmaz. Yazılan bir
  adres (ör. `ornek.com`) yine tarayıcıda açılır.

Düzeltilen:

- Gizli tepsi simgeleri okun yerinde değil, çubuğun üstünde açılır. Ok yerinde kalır, açıkken ters döner ve bir daha basınca
  onları kapatır.

## v0.7.1-bar.4

Düzeltilen:

- Hap çubuğun bir ucundaysa Başlat artık haptan değil, Başlat düğmesinin üstünden açılır; Windows tuşuyla da. Ana panel, müzik, pano
  ve bildirim gibi haptan açılan öteki paneller de çubuğun üstünde açılır; ortadaki uygulamalar kaybolmaz ve yerinden oynamaz.

## v0.7.1-bar.3

Yeni:

- Haptaki bildirime tıklayınca önce tamamı açılır: uzun yazı kısalmadan, gerekirse kaydırılarak okunur. *Aç* gönderen uygulamaya
  götürür, *Kaldır* bildirimi siler, çarpı yalnızca paneli kapatır. İndirilen dosya, zamanlayıcı ve ajan bildirimleri eskisi gibi çalışır.

Düzeltilen:

- *Windows bildirimlerini gizle* açıkken, düğmesi olduğu için yerinde bırakılan bir Windows bildirimi hapta ikinci kez gösterilmez.

## v0.7.1-bar.2

Düzeltilen:

- Hap çubuğun bir ucundaysa bildirim gelince veya şarkı değişince ortadaki uygulamalar artık sağa sola kaymaz. Hapa hep aynı
  genişlikte bir yer ayrılır; sığmayan uzun yazılar kısaltılır.

## v0.7.1-bar.1

Yeni:

- Kartlar: çubukta kendi metnin ve arkasında bir panel; bir dosyadan veya https adresinden. Neyi okuduğuna izin verene kadar kapalı ([CARDS.md](CARDS.md)).
- Başlat'ta sabitlenen uygulamalar adlandırılmış gruplara ayrılabilir.
- Bütün ölçümler tek adada toplanabilir.
- Çubuğun uçlarındaki adalar ortadakilerin yanına gelip ortada tek sıra olabilir.
- Haptaki müzik yalnızca kapak resmi olarak gösterilebilir; Ana panel selamlama yerine tarihle başlayabilir.
- Oturum açılışında daha hızlı başlama seçeneği.
- Tepsi simgeleri siyah beyaz çizilebilir.
- Windows'un ayrı tuttuğu VPN bağlantıları da listelenir ve bağlanır.

Düzeltilen:

- Uykudan sonra çubuk hemen ve bütün olarak geri gelir; ekran kartı aygıtı gerektiğinde yenilenir.
- Tepsi simgeleri: eksik kalanlar, gizliyken görünenler, tek tıklamaya cevap vermeyenler.
- Alt+Tab ve Win tuşu, başka bir program tuşu tutunca iki kez açılmaz.
- Smooth yönetici olarak çalışsa da açtığı programlar yönetici haklarını almaz.
- Yeniden başlatmadan sonra uygulamalar yalnızca Windows'ta öyle ayarlıysa açılır.
- Ayarlar açık kalır ve ekranlar arasında taşınabilir.

Kapatılan:

- Program kendisi yeni sürüm aramaz: asıl Smooth'un dosyası bizimkinin yerine geçerdi. Yeni sürümler [BARSMOOTH.md](BARSMOOTH.md) ile gelir.
