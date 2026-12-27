//! Was der Dienst im lokalen Netz von der App weiß (`Gastgeber`): Kopplungen,
//! Personen und eigene Geräte.

use super::*;

/*
 * Wer gepaart ist -- eine kleine Datei im App-Ordner, nicht die SQLite.
 *
 * Paarungen reisen nicht mit dem Abgleich (jedes Geraet kennt seine eigenen),
 * und der Dienst fragt sie mitten im TLS-Gespraech ab, ohne auf die Sperre der
 * Datenbank warten zu duerfen.
 */
pub struct NahGastgeber {
    pfad: PathBuf,
    name: std::sync::Mutex<String>,
    gepaart: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    /// Das oeffentliche Kontosiegel dieses Geraets -- Koppeln geht nur
    /// zwischen Geraeten desselben Kontos. Frisch gehalten von `nah_lage`.
    pub(super) konto: std::sync::Mutex<Option<String>>,
    /// Aus welchem Kontoschluessel `konto` stammt (`direktpost::konto_stempel`).
    pub(super) konto_stempel: std::sync::Mutex<Option<(std::time::SystemTime, u64)>>,
    /// Der eigene Fingerabdruck -- von ihm aus traegt die Kette der Person.
    /// Gesetzt von `person_anlegen`.
    ich: std::sync::Mutex<Option<String>>,
    speicher: openany_nahbereich::GemeinsamerSpeicher,
    inhalte: Arc<openany_store::Inhalte>,
    /// Wie oft ein anderes Geraet hier etwas geaendert hat. Die Oberflaeche
    /// vergleicht nur, ob die Zahl gewachsen ist.
    pub(crate) angenommen: std::sync::atomic::AtomicU64,
    /// Die Person hinter diesem Geraet (`nah/person.json`). Darin steht
    /// nichts Geheimes -- Zertifikate und Unterschriften sind zum Zeigen da.
    person: std::sync::Mutex<Option<openany_nahbereich::Person>>,
    /// Offene Einladungen in lokale Projekte, in beide Richtungen.
    pub(crate) einladungen: openany_nahbereich::einladen::GemeinsameEinladungen,
    /// Zaehler: Sind Chat-Nachrichten angekommen? Die Oberflaeche vergleicht
    /// nur, ob er gewachsen ist (eigener Zaehler: ein Chat soll die offene
    /// Ansicht nicht neu aufbauen, nur nachlesen).
    pub(crate) chat: std::sync::atomic::AtomicU64,
    /// Wer gerade eine Notiz bearbeitet, die dieses Geraet zum Bearbeiten
    /// freigibt (sperren.rs) -- ein Mitglied vor Ort, oder diese Person
    /// selbst.
    pub(crate) sperren: openany_nahbereich::sperren::GemeinsameSperren,
    /// Gemeinsam schreiben (openany-nahbereich/src/sitzungen.rs): die
    /// Sitzungen, deren Knoten dieses Geraet ist.
    pub(crate) sitzungen: openany_nahbereich::sitzungen::GemeinsameSitzungen,
    /// Die Personen ANDERER Menschen, die mit diesem Geraet ein Projekt
    /// teilen (`nah/personen.json`, nach Personen-Id).
    fremde: std::sync::Mutex<std::collections::BTreeMap<String, openany_nahbereich::Person>>,
    /// Direktnachrichten vor Ort: Absender, Blockierte, Postausgang
    /// (direktbefehle.rs).
    pub(crate) direkt: direktbefehle::DirektStand,
    /// Seit wann ein Geraet gepaart ist (`nah/gepaart-seit.json`, nach
    /// Fingerabdruck) -- fuer „seit …" in „Meine Geraete". Geraete, die vor
    /// diesem Vermerk gepaart wurden, stehen nicht darin.
    seit: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    /// Die eigenen Geraete, wie das Verzeichnis des Kontos sie zuletzt
    /// nannte (`nah/eigene-geraete.json`): Geraet -> Fingerabdruck. Zu einem
    /// zurueckgezogenen nennt der Server den Fingerabdruck nicht mehr;
    /// welche Kopplung dann faellt, steht nur hier.
    eigene: std::sync::Mutex<std::collections::BTreeMap<i64, String>>,
    /// Was nach einer Kopplung vom anderen Geraet dazukam (geheimnisse.rs),
    /// nach Fingerabdruck -- fuer die Zeile „Uebernommen: …“. Steht ein
    /// Geraet hier, ist sein Stand geholt.
    pub(crate) uebernommen: std::sync::Mutex<
        std::collections::BTreeMap<String, crate::konto::geheimnisse::Uebernommen>,
    >,
}

impl NahGastgeber {
    pub(crate) fn laden(
        pfad: &std::path::Path,
        name: String,
        speicher: openany_nahbereich::GemeinsamerSpeicher,
        inhalte: Arc<openany_store::Inhalte>,
    ) -> Self {
        let gepaart = std::fs::read_to_string(pfad)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let person = std::fs::read_to_string(pfad.with_file_name("person.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let fremde = std::fs::read_to_string(pfad.with_file_name("personen.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let seit = std::fs::read_to_string(pfad.with_file_name("gepaart-seit.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let eigene = std::fs::read_to_string(pfad.with_file_name("eigene-geraete.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let g = Self {
            eigene: std::sync::Mutex::new(eigene),
            person: std::sync::Mutex::new(person),
            einladungen: Default::default(),
            chat: Default::default(),
            sperren: Default::default(),
            sitzungen: Default::default(),
            fremde: std::sync::Mutex::new(fremde),
            seit: std::sync::Mutex::new(seit),
            uebernommen: Default::default(),
            direkt: direktbefehle::DirektStand::laden(
                pfad.parent().unwrap_or(std::path::Path::new(".")),
            ),
            pfad: pfad.to_path_buf(),
            name: std::sync::Mutex::new(name),
            gepaart: std::sync::Mutex::new(gepaart),
            konto: std::sync::Mutex::new(None),
            konto_stempel: std::sync::Mutex::new(None),
            ich: std::sync::Mutex::new(None),
            speicher,
            inhalte,
            angenommen: Default::default(),
        };
        g.sich_nicht_selbst_kennen();
        g
    }

    /// Die eigene Person -- Id und fruehere Ids.
    /// Der Fingerabdruck dieses Geräts, sobald es eine Person hat.
    pub(crate) fn mein_fingerabdruck(&self) -> Option<String> {
        self.ich.lock().ok().and_then(|i| i.clone())
    }

    pub(crate) fn eigene_ids(&self) -> std::collections::BTreeSet<String> {
        use openany_nahbereich::Gastgeber;
        self.person()
            .map(|p| std::iter::once(p.personen_id).chain(p.frueher).collect())
            .unwrap_or_default()
    }

    /// Die eigene Person ist weder eine fremde noch ein bestaetigter oder
    /// blockierter Kontakt.
    /// Teilten sich zwei Geraete versehentlich eine Personen-Id, blieben
    /// solche Eintraege liegen -- beim Laden fallen sie weg.
    fn sich_nicht_selbst_kennen(&self) {
        let eigene = self.eigene_ids();
        if eigene.is_empty() {
            return;
        }
        if let Ok(mut f) = self.fremde.lock() {
            let vorher = f.len();
            f.retain(|id, _| !eigene.contains(id));
            if f.len() != vorher {
                let _ = crate::system::sicherschreiben::json(
                    &self.pfad.with_file_name("personen.json"),
                    &*f,
                );
            }
        }
        self.direkt.nicht_als_kontakt(&eigene);
    }

    pub(crate) fn name_setzen(&self, name: String) {
        if let Ok(mut n) = self.name.lock() {
            *n = name;
        }
    }

    /// Beim ersten Start die Person anlegen; danach den Geraetenamen in ihr
    /// nachfuehren (ein neuer Eintrag nur, wenn er sich geaendert hat).
    pub(crate) fn person_anlegen(&self, ident: &openany_nahbereich::Identitaet, geraetename: &str) {
        use openany_nahbereich::Gastgeber;
        if let Ok(mut ich) = self.ich.lock() {
            *ich = Some(ident.fingerabdruck.clone());
        }
        let neu = match self.person() {
            Some(mut p) => {
                let vorher = p.eintraege.len();
                if p.umbenennen(ident, geraetename).is_err() || p.eintraege.len() == vorher {
                    return;
                }
                p
            }
            None => match openany_nahbereich::Person::neu(ident, geraetename) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Keine Person angelegt: {e}");
                    return;
                }
            },
        };
        self.person_merken(neu);
    }

    /// Die Personen anderer Menschen, die dieses Geraet kennt: Id -> Name.
    pub(crate) fn fremde_personen(&self) -> std::collections::BTreeMap<String, String> {
        self.fremde
            .lock()
            .map(|f| {
                f.iter()
                    .map(|(id, p)| (id.clone(), direktbefehle::anzeigename(p)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Die Person eines ANDEREN Menschen, so dieses Geraet sie kennt.
    pub(crate) fn fremde_person(&self, id: &str) -> Option<openany_nahbereich::Person> {
        self.fremde.lock().ok()?.get(id).cloned()
    }

    /// Eine bekannte Person: die eigene oder eine fremde, auch unter einer
    /// frueheren Id. Wer heute so heisst, geht vor: Fruehere Ids behauptet
    /// eine Person ueber sich selbst. Ist unter `id` jemand vor Ort bestaetigt,
    /// zaehlen sie nur, wenn die Person eines der bestaetigten Geraete nennt.
    pub(crate) fn bekannte_person(&self, id: &str) -> Option<openany_nahbereich::Person> {
        use openany_nahbereich::Gastgeber;
        let passt = |p: &openany_nahbereich::Person| {
            p.personen_id == id || p.frueher.iter().any(|f| f == id)
        };
        if let Some(p) = self.person().filter(passt) {
            return Some(p);
        }
        let fremde = self.fremde.lock().ok()?;
        if let Some(p) = fremde.get(id) {
            return Some(p.clone());
        }
        let bestaetigt = self.direkt.angenommen_von(id);
        fremde
            .values()
            .find(|p| {
                passt(p)
                    && bestaetigt
                        .as_ref()
                        .is_none_or(|b| p.eintraege.iter().any(|e| b.contains(&e.fingerabdruck)))
            })
            .cloned()
    }

    pub(super) fn person_name(&self, name: &str) {
        use openany_nahbereich::Gastgeber;
        if let Some(mut p) = self.person() {
            p.name = name.to_string();
            self.person_merken(p);
        }
    }

    fn schreiben(&self, liste: &std::collections::BTreeMap<String, String>) {
        if let Some(ordner) = self.pfad.parent() {
            let _ = std::fs::create_dir_all(ordner);
        }
        let _ = crate::system::sicherschreiben::json(&self.pfad, liste);
    }

    /// Seit wann mit `fp` gepaart ist -- `None` bei Paaren von vor dem Vermerk.
    pub(crate) fn gepaart_seit(&self, fp: &str) -> Option<String> {
        self.seit.lock().ok()?.get(fp).cloned()
    }

    fn seit_setzen(&self, fp: &str, an: bool) {
        if let Ok(mut s) = self.seit.lock() {
            if an {
                s.entry(fp.to_string()).or_insert_with(crate::jetzt);
            } else {
                s.remove(fp);
            }
            let _ = crate::system::sicherschreiben::json(
                &self.pfad.with_file_name("gepaart-seit.json"),
                &*s,
            );
        }
    }

    pub(crate) fn gepaarte(&self) -> Vec<(String, String)> {
        self.gepaart
            .lock()
            .map(|l| l.iter().map(|(f, n)| (f.clone(), n.clone())).collect())
            .unwrap_or_default()
    }

    /// Nach dem Blick ins Verzeichnis des eigenen Kontos: die Geraete merken
    /// und die Kopplung mit jedem vergessen, das inzwischen zurueckgezogen
    /// ist. Gibt deren Fingerabdruecke zurueck.
    ///
    /// Der Vermerk bleibt stehen, bis das Geraet neu gekoppelt oder unter
    /// einem neuen Eintrag wieder dabei ist: Ein eigenes Geraet, das vom
    /// Zurueckziehen noch nichts weiss, bringt es beim Abgleich in der Naehe
    /// sonst in die Personenkette zurueck.
    ///
    /// Nur wer dort ausdruecklich zurueckgezogen steht, faellt weg. Fehlt ein
    /// Geraet nur, bleibt die Kopplung -- nach einer neuen Anmeldung hat es
    /// kurz keine Bindung.
    pub(crate) fn eigene_geraete_merken(
        &self,
        jetzt: &std::collections::BTreeMap<i64, String>,
        zurueckgezogen: &[i64],
    ) -> Vec<String> {
        let weg = self.eigene_aendern(|alle| {
            let mut weg = Vec::new();
            for g in zurueckgezogen {
                let Some(fp) = alle.get(g).cloned() else {
                    continue;
                };
                if jetzt.values().any(|f| *f == fp) {
                    // Unter einem anderen Eintrag wieder dabei.
                    alle.remove(g);
                } else {
                    weg.push(fp);
                }
            }
            alle.extend(jetzt.iter().map(|(g, f)| (*g, f.clone())));
            weg
        });
        weg.into_iter()
            .filter(|fp| self.haelt_fuer_eigenes(fp))
            .inspect(|fp| self.vergessen(fp))
            .collect()
    }

    /// Ist `fp` hier gekoppelt oder steht es in der eigenen Personenkette?
    /// Dieses Geraet selbst nicht.
    fn haelt_fuer_eigenes(&self, fp: &str) -> bool {
        use openany_nahbereich::Gastgeber;
        if self.mein_fingerabdruck().as_deref() == Some(fp) {
            return false;
        }
        self.ist_gepaart(fp)
            || self
                .person()
                .is_some_and(|p| p.eintraege.iter().any(|e| e.fingerabdruck == fp))
    }

    fn eigene_aendern<T>(
        &self,
        f: impl FnOnce(&mut std::collections::BTreeMap<i64, String>) -> T,
    ) -> T {
        let mut alle = self.eigene.lock().unwrap_or_else(|e| e.into_inner());
        let vorher = alle.clone();
        let ergebnis = f(&mut alle);
        if *alle != vorher {
            let _ = crate::system::sicherschreiben::json(
                &self.pfad.with_file_name("eigene-geraete.json"),
                &*alle,
            );
        }
        ergebnis
    }

    pub(super) fn vergessen(&self, fp: &str) {
        if let Ok(mut l) = self.gepaart.lock() {
            l.remove(fp);
            self.schreiben(&l);
        }
        self.seit_setzen(fp, false);
        self.aus_person_nehmen(fp);
    }

    /// `fp` gehoert nicht (mehr) zur eigenen Person: zurueckgezogen, oder es
    /// hat sich beim Koppeln als Geraet eines anderen Kontos gezeigt.
    fn aus_person_nehmen(&self, fp: &str) {
        use openany_nahbereich::Gastgeber;
        let Some(ich) = self.ich.lock().ok().and_then(|i| i.clone()) else {
            return;
        };
        if fp == ich {
            return;
        }
        if let Some(p) = self.person() {
            if p.eintraege
                .iter()
                .any(|e| e.fingerabdruck == fp || e.buerge == fp)
            {
                self.person_merken(p.ohne_geraet(fp, &ich));
            }
        }
    }
}

impl openany_nahbereich::Gastgeber for NahGastgeber {
    fn mein_name(&self) -> String {
        self.name.lock().map(|n| n.clone()).unwrap_or_default()
    }
    fn gepaart(&self, fingerabdruck: &str, name: &str) {
        // Frisch gekoppelt zaehlt: Dass sein frueherer Eintrag zurueckgezogen
        // ist, loest die neue Kopplung nicht wieder auf.
        self.eigene_aendern(|alle| alle.retain(|_, f| f != fingerabdruck));
        if let Ok(mut l) = self.gepaart.lock() {
            l.insert(fingerabdruck.to_string(), name.to_string());
            self.schreiben(&l);
        }
        self.seit_setzen(fingerabdruck, true);
    }
    fn ist_gepaart(&self, fingerabdruck: &str) -> bool {
        self.gepaart
            .lock()
            .map(|l| l.contains_key(fingerabdruck))
            .unwrap_or(false)
    }
    fn konto(&self) -> Option<String> {
        self.konto.lock().ok().and_then(|k| k.clone())
    }
    fn fremdes_geraet(&self, fingerabdruck: &str) {
        self.aus_person_nehmen(fingerabdruck);
    }
    fn geheimnisse(&self) -> Option<serde_json::Value> {
        let zustand = GETEILT.get()?;
        serde_json::to_value(crate::konto::geheimnisse::bilden(zustand)).ok()
    }
    fn kontoname(&self) -> Option<String> {
        crate::konto::kontonah::kontoname(GETEILT.get()?)
    }
    fn freischalten(
        &self,
        anrufer: &str,
        wunsch: openany_nahbereich::dienst::Freischaltwunsch,
    ) -> bool {
        match GETEILT.get() {
            Some(z) => crate::konto::kontonah::freischalten(z.clone(), anrufer, wunsch),
            None => false,
        }
    }
    fn speicher(&self) -> Option<openany_nahbereich::GemeinsamerSpeicher> {
        Some(self.speicher.clone())
    }
    fn inhalte(&self) -> Option<Arc<openany_store::Inhalte>> {
        Some(self.inhalte.clone())
    }
    fn person(&self) -> Option<openany_nahbereich::Person> {
        self.person.lock().ok().and_then(|p| p.clone())
    }
    fn person_merken(&self, person: openany_nahbereich::Person) {
        let _ =
            crate::system::sicherschreiben::json(&self.pfad.with_file_name("person.json"), &person);
        if let Ok(mut p) = self.person.lock() {
            *p = Some(person);
        }
    }
    fn einladungen(&self) -> Option<openany_nahbereich::einladen::GemeinsameEinladungen> {
        Some(self.einladungen.clone())
    }
    /// Welche Geraete gelten, hat der Aufrufer geprueft. Hier faellt weg,
    /// was sonst einen anderen verdraengte: eine fruehere Id, unter der schon
    /// jemand anderes bekannt ist -- oder dieses Konto selbst.
    fn person_fremd_merken(&self, mut person: openany_nahbereich::Person) {
        let eigene = self.eigene_ids();
        if let Ok(mut f) = self.fremde.lock() {
            person.frueher.retain(|id| {
                !eigene.contains(id)
                    && !f.values().any(|p| {
                        p.personen_id != person.personen_id
                            && (p.personen_id == *id || p.frueher.contains(id))
                    })
            });
            match f.get_mut(&person.personen_id) {
                Some(da) => da.zusammenlegen(&person),
                None => {
                    f.insert(person.personen_id.clone(), person);
                }
            }
            let _ = crate::system::sicherschreiben::json(
                &self.pfad.with_file_name("personen.json"),
                &*f,
            );
        }
    }
    fn projekt_aufgenommen(&self) {
        self.angenommen();
    }
    fn sperren(&self) -> Option<openany_nahbereich::sperren::GemeinsameSperren> {
        Some(self.sperren.clone())
    }
    fn sitzungen(&self) -> Option<openany_nahbereich::sitzungen::GemeinsameSitzungen> {
        Some(self.sitzungen.clone())
    }
    fn chat_angekommen(&self) {
        self.chat.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn direkt_annehmen(
        &self,
        n: &openany_nahbereich::direkt::DirektNachricht,
        anrufer: &str,
    ) -> Result<(), String> {
        direktbefehle::annehmen(self, n, anrufer)
    }
    fn kontakt_bestaetigt(&self, person: openany_nahbereich::Person, geraet: &str) {
        direktbefehle::kontakt_merken(self, &person, geraet);
    }
    fn direkt_angekommen(&self) {
        self.direkt
            .zaehler
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn person_ist_konto(&self, id: &str, konto: &str) -> bool {
        crate::projekte::buergen::konto_von(id)
            .is_some_and(|k| k.trim().to_lowercase() == konto.trim().to_lowercase())
    }
    fn person_von(&self, id: &str) -> Option<openany_nahbereich::Person> {
        self.bekannte_person(id)
    }
    fn besorger(&self) -> Option<Arc<dyn openany_nahbereich::dienst::Besorger>> {
        Some(Arc::new(Besorgen))
    }
    fn server_pruefer(&self) -> Option<Arc<dyn openany_nahbereich::sitzungen::ServerPruefer>> {
        Some(Arc::new(serverpruefer::ServerPruefen))
    }
    fn angenommen(&self) {
        self.angenommen
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
