# Eklenti sistemi: tasarım taslağı

Durum: 1. aşama (kartlar) yazıldı, biçimi [CARDS.md](CARDS.md) anlatıyor. 2. aşama karar bekliyor, kodu yok. 30 Aralık 2026.

## Öneri

Sistemi iki aşamaya ayıralım ve şimdilik yalnızca birincisini yapalım.

1. **Kartlar.** Eklenti sadece bir metin dosyasıdır: "şu adresi ya da dosyayı oku, şu değeri göster" der. Smooth okur ve çizer. Eklentinin hiçbir kodu çalışmaz.
2. **Programlar.** Eklenti bir programdır, düğmelere cevap verebilir. Kullanıcının yapabildiği her şeyi yapabilir, bu yüzden ayrı bir karar ister.

Kartlar isteklerin gösterme kısmını karşılar ve kötü bir eklentinin verebileceği zararı küçük tutar.

## İnsanlar ne istiyor?

| İstek | Kart yeter mi? |
|---|---|
| Benzin fiyatı (#880) | Evet, fiyatı JSON olarak veren bir adres varsa |
| HWiNFO sıcaklıkları (#116 altında) | Değerleri dosyaya yazan küçük bir betikle evet |
| Fan hızı ve sıcaklık adası (#341 altında) | Göstermeye evet, "tam hız" düğmesine hayır |
| Lamba anahtarı (#341 altında) | Hayır, program gerekir |
| Oynatıcıda beğen düğmesi (#150) | Hayır, komut çalıştırmak gerekir |
| Başka bir konuşma tanıma motoru (#1787) | Hayır, iki aşama da bunu kapsamaz |
| Genel eklenti desteği (#868, #1922) | Kısmen |

Betiklerin Smooth'u yönetmesi (#29, PR #1779) ters yönde bir iştir ve bu taslağın dışındadır.

Projenin sahibi #341'e "birçok isteğin en iyi cevabı" dedi. Ancak biçim yıllarca sabit kalacağı için adaların oturmasını bekliyor ve PR'ı açık tutuyor.

## Aşama 1: kartlar

Her kartın `%LOCALAPPDATA%\Smooth\plugins\` altında kendi klasörü ve içinde bir `plugin.toml` dosyası olur:

```toml
format = 1
name = "Benzin"
icon = "⛽"
source = "https://ornek.com/fiyat.json"   # ya da bilgisayardaki bir dosyanın tam yolu
every = 30                                # dakika, yalnızca adresler için
stale_after = 120                         # dakika, sonra değer soluk görünür

[values]
fiyat = "/data/0/price"                   # JSON içindeki yeri

[show]
text = "{fiyat} ₺"

[[panel]]
title = "95 oktan"
sub = "{fiyat} ₺"
```

Kaynak, PR #341'in biçimini doğrudan da verebilir (`{"icon", "text", "panel"}`). O zaman `[values]` ve `[show]` gerekmez. Bizimki ayrı bir biçim olmaz ve #341 bir gün kabul edilirse kartlar kolay taşınır.

### İzinler

| Kart yapabilir | Kart yapamaz |
|---|---|
| Tek bir `https://` adresini ya da tek bir dosyayı okumak | Program veya komut çalıştırmak |
| Yazı, simge, çubuk ve çizgi grafik göstermek | Resim indirmek, kendi arayüzünü çizmek |
| Tıklanınca izinli bir sitedeki sayfayı açmak | Dosya yazmak, tuşları, panoyu veya bildirimleri okumak |

### Güvenlik kuralları

- **Kapalı gelir.** Açarken Smooth sorar: "Bu kart ornek.com adresine 30 dakikada bir bağlanacak." Dosya okuyorsa tam yolunu gösterir.
- **Değişirse yeniden sorar.** Onay, `plugin.toml` dosyasının özetiyle birlikte saklanır. Dosya değişince kart kapanır.
- **Okunan dosya dışarı gitmez.** Adres sabittir, içine değer konamaz.
- **Ağ yolları reddedilir.** `\\sunucu\...` gibi bir yol, Windows oturum bilgisini o sunucuya gönderebilir.
- **Başka siteye yönlendirme reddedilir.** Kartlar için `web::card` bunu denetler.
- **Bağlantılar sınırlıdır.** Yalnızca `https://` ve yalnızca kaynağın sitesi ya da dosyada yazan siteler açılır.
- **Boyutlar sınırlıdır.** Cevap en çok 1 MB, yazı 40 karakter, panel 50 satır.
- **Anahtar saklanmaz.** Şifre veya API anahtarı isteyen adresler ilk sürümde desteklenmez.

Kalan risk: adresin sahibi IP adresini ve Smooth'un ne zaman açık olduğunu görür, yanlış bilgi de gösterebilir.

### Smooth'un kurallarına uyum

- Dosya değişince Windows haber verir, sürekli bakılmaz. AI limitlerinde bu zaten böyle çalışıyor.
- Adresler yalnızca kart ekrandayken ve en sık 5 dakikada bir sorulur.
- Veri eskiyse soluk görünür, okunamıyorsa "veri yok" yazar. Yanlış bir sayı doğruymuş gibi durmaz.
- Biçimi okuyan kod `core` içinde, testleriyle durur. Yeni bağımlılık gerekmez.

### Eski sürüme dönüş

0.7.1 tanımadığı adayı atlar, diğer adaların sırasını korur; ayrıştırıcıyı bununla denedim. Ancak ayarları kaydederse kartın çubuktaki yeri kaybolur. Bu yüzden onaylar `config.toml` yerine ayrı bir `plugins.json` dosyasında durmalı.

## Aşama 2: programlar

PR #341 bunun iyi bir başlangıcı. Okuduğum süreç kodunda kötü niyetli bir şey görmedim, ama PR'ın tamamını incelemedim. Smooth kapanınca eklentiyi de kapatıyor ve sandbox olmadığını açıkça söylüyor. Almadan önce şunları değiştirirdim:

- **Açma onayı:** Orada adanın `config.toml` içinde yazması programı başlatmaya yetiyor. Kartlardaki onay burada da olmalı ve komutu göstermeli.
- **Değişen komut:** `plugin.toml` sonradan değişirse yeni komut sorulmadan çalışır.
- **İşten çıkma izni:** Eklentinin başlattığı bir program Smooth kapandıktan sonra da açık kalabiliyor. Varsayılan olarak kapalı olmalı.

Asıl soru yalıtım. Windows'un AppContainer özelliği bir programın dosyalara ve ağa erişimini kesebilir, ama Python ve PowerShell gibi araçlarla sorun çıkarabilir. Karar vermeden önce küçük bir denemeyle ölçmek gerekir.

## Bilerek dışarıda kalanlar

- **Eklenti mağazası.** #880 istiyor, ama içeriği sürekli denetleyecek biri gerekir. Projede zararlı komut içeren yorumlar zaten bir sorun oldu (#776).
- **Smooth'un içine yüklenen kod.** Tek bir hata bütün çubuğu düşürür.
- **Otomatik güncellenen eklentiler.** Onaylanan şey sonradan değişmemeli.

## Aşama 1'in iş sırası

1. `core`: dosyayı ve cevabı okuma, sınırlar, testler (bozuk ve kötü niyetli örneklerle).
2. `platform`: yönlendirme sınırı ve ağ yollarının reddi.
3. `shell`: ada, panel, ayarlardaki liste ve onay ekranı, 39 dilde metinler.
4. Üç örnek: dosyadan sıcaklık, adresten fiyat, #341 biçiminde hazır veri.
5. Canlı deneme: açma, dosya değişince kapanma, internet kesilmesi, eski veri, boşta işlemci kullanımı.

## Kabul edilen bedel

Asıl proje ileride başka bir biçim seçerse kartları uyarlamamız gerekir. #341'in biçimini kullanmak ve dosyaya `format = 1` yazmak bunu ucuzlatır, tamamen önlemez.
