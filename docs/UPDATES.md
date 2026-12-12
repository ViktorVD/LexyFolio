# Installeren en bijwerken

## Voor gebruikers

### LexyFolio installeren

1. Ga naar [Releases](https://github.com/ViktorVD/LexyFolio/releases/latest).
2. Download onder **Assets** het bestand `LexyFolio_x.y.z_x64-setup.exe`.
3. Dubbelklik erop. Er zijn geen beheerdersrechten nodig.
4. Windows kan *"Windows heeft uw pc beschermd"* tonen, omdat de installer nog geen
   betaald Microsoft-certificaat heeft. Klik op **Meer info → Toch uitvoeren**.
5. Open LexyFolio, kies een pincode en **schrijf je herstelcode op papier**.

### Bijwerken

Je hoeft niets te doen. Na het openen kijkt LexyFolio of er een nieuwe versie is.
Zo ja, dan verschijnt bovenaan:

> **Er is een nieuwe versie: 0.2.0**  · *Later* · **Nu bijwerken**

Klik op **Nu bijwerken**. De app downloadt de update, controleert de digitale handtekening,
installeert ze en start opnieuw. **Je gegevens blijven gewoon bewaard**: ze staan los van het
programma in `%APPDATA%\com.lexyfolio.app`.

Zelf controleren kan altijd via **Instellingen → Updates → Nu controleren**.
Wil je geen meldingen, zet dan het vinkje *Automatisch melden* uit.

### Waarom is dit veilig?

Elke update is ondertekend met een geheime sleutel die alleen de maker heeft. LexyFolio
installeert **alleen** updates met een geldige handtekening, en weigert ook oudere versies
die als "nieuw" worden aangeboden. Zelfs wie het GitHub-account zou overnemen, kan zonder die
sleutel geen valse update verspreiden.

---

## Voor de maker

### Eenmalig: de ondertekeningssleutel

1. Voer `scripts\sleutel-maken.bat` uit (of handmatig:
   `npx @tauri-apps/cli signer generate -w %USERPROFILE%\.lexyfolio-signing\lexyfolio.key`).
   Kies een sterk wachtwoord.
2. Zet de **publieke** sleutel (`lexyfolio.key.pub`) in `src-tauri/tauri.conf.json` bij
   `plugins.updater.pubkey`. Die mag openbaar zijn.
3. Zet op GitHub onder **Settings → Secrets and variables → Actions → New repository secret**:
   * `TAURI_SIGNING_PRIVATE_KEY`: de volledige inhoud van `lexyfolio.key`
   * `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: het wachtwoord
4. Bewaar `lexyfolio.key` en het wachtwoord in je **wachtwoordmanager** en op een **USB-stick**.
   Verwijder daarna het bestand van je laptop.

> De geheime sleutel komt **nooit** in de repository. `.gitignore` blokkeert `*.key`.

### Een nieuwe versie uitbrengen

1. Verhoog het versienummer in `package.json`, `src-tauri/tauri.conf.json` en
   `src-tauri/Cargo.toml` (bv. `0.2.0`) en vul `CHANGELOG.md` aan.
2. Commit en push naar `main`.
3. Maak een tag en push die:
   ```
   git tag v0.2.0
   git push origin v0.2.0
   ```
4. GitHub Actions bouwt de installer, ondertekent ze en maakt een **concept**-release met
   `latest.json`.
5. Controleer de release op GitHub en klik op **Publish release**. Pas dan zien gebruikers de update.

### De sleutel vervangen (bv. elk jaar, of bij een vermoedelijk lek)

1. Maak een nieuwe sleutel (stap 1 hierboven, andere bestandsnaam).
2. Zet de **nieuwe publieke** sleutel in `tauri.conf.json`, maar laat de **oude geheime**
   sleutel nog in de GitHub Secrets staan.
3. Breng een versie uit. Die is nog met de oude sleutel ondertekend, dus alle gebruikers
   installeren ze. Vanaf dan vertrouwt hun app alleen nog de nieuwe sleutel.
4. Vervang de GitHub Secrets door de nieuwe geheime sleutel en het nieuwe wachtwoord.
5. Vernietig de oude sleutel.

### Sleutel kwijt?

Dan kunnen bestaande installaties geen automatische updates meer krijgen. Maak een nieuwe
sleutel, breng een versie uit en vraag gebruikers die ene keer de installer handmatig te
downloaden. Daarna werkt het automatisch bijwerken weer.

### Nieuwe laptop?

De sleutel hoeft niet op je laptop: GitHub ondertekent met het Secret. `git clone` volstaat.
