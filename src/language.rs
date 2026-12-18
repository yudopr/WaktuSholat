use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum UiLanguage {
    English,
    #[default]
    Indonesian,
    Arabic,
}

impl UiLanguage {
    pub const ALL: [Self; 3] = [Self::English, Self::Indonesian, Self::Arabic];

    pub const OPTIONS: [&'static str; 3] =
        ["EN · English", "ID · Bahasa Indonesia", "AR · العربية"];
    pub fn from_index(index: isize) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }
    pub fn names(self) -> [&'static str; 8] {
        match self {
            Self::English => [
                "Imsak", "Fajr", "Sunrise", "Duha", "Dhuhr", "Asr", "Maghrib", "Isha",
            ],
            Self::Indonesian => crate::schedule::EVENTS,
            Self::Arabic => [
                "الإمساك",
                "الفجر",
                "الشروق",
                "الضحى",
                "الظهر",
                "العصر",
                "المغرب",
                "العشاء",
            ],
        }
    }
    pub fn locale(self) -> &'static str {
        match self {
            Self::English => "en_US",
            Self::Indonesian => "id_ID",
            Self::Arabic => "ar_EG@calendar=gregorian",
        }
    }

    pub fn text(self, original: &str) -> &str {
        if self == Self::Indonesian {
            return original;
        }
        let (en, ar) = match original {
            "Pengaturan" => ("Settings", "الإعدادات"),
            "Lokasi & tampilan" => ("Location & appearance", "الموقع والمظهر"),
            "Cari kota" => ("Search cities", "ابحث عن مدينة"),
            "Tampilan menu bar" => ("Menu bar display", "عرض شريط القوائم"),
            "Ikon saja" => ("Icon only", "الأيقونة فقط"),
            "Sholat + waktu" => ("Prayer + time", "الصلاة والوقت"),
            "Hitung mundur" => ("Countdown", "العد التنازلي"),
            "Waktu + mundur" => ("Time + timer", "الوقت والعد"),
            "Sholat + hitung mundur" => ("Prayer + countdown", "الصلاة والعد التنازلي"),
            "Sholat + waktu + hitung mundur" => {
                ("Prayer + time + countdown", "الصلاة والوقت والعد التنازلي")
            }
            "Bahasa aplikasi" => ("App language", "لغة التطبيق"),
            "Bahasa nama sholat" => ("Prayer names", "لغة أسماء الصلوات"),
            "Pengingat" => ("Reminders", "التذكيرات"),
            "Ingatkan lebih\nawal" => ("Remind me\nbefore", "ذكّرني قبل الموعد"),
            "mnt" => ("min", "د"),
            "Bunyikan saat waktunya" => ("Alert at prayer time", "تنبيه عند دخول الوقت"),
            "Waktu yang diingatkan" => ("Times to remind me about", "أوقات التذكير"),
            "Suara" => ("Sound", "الصوت"),
            "Suara pengingat" => ("Reminder sound", "صوت التذكير"),
            "Senyap" => ("Silent", "صامت"),
            "Suara sistem" => ("System sound", "صوت النظام"),
            "Adzan lokal" => ("Local adhan", "أذان من الجهاز"),
            "Pilih audio…" => ("Choose audio…", "اختر صوتًا…"),
            "Pratinjau" => ("Preview", "معاينة"),
            "Hentikan" => ("Stop", "إيقاف"),
            "Adzan penuh hanya ketika app berjalan dan Mac terjaga." => (
                "Full adhan plays only while the app is running and your Mac is awake.",
                "يعمل الأذان الكامل فقط عندما يكون التطبيق مفتوحًا والـ Mac مستيقظًا.",
            ),
            "Audio lokal" => ("Local audio", "ملف الصوت"),
            "File tidak ditemukan" => ("File not found", "الملف غير موجود"),
            "Belum ada audio lokal" => ("No audio file selected", "لم يتم اختيار ملف صوتي"),
            "Klik Terapkan untuk menyimpan pilihan audio." => (
                "Click Apply to save the audio selection.",
                "اضغط على تطبيق لحفظ اختيار الصوت.",
            ),
            "Pilih audio adzan" => ("Choose adhan audio", "اختر ملف الأذان"),
            "Pilih" => ("Choose", "اختيار"),
            "Pilih file adzan lokal yang tersedia." => (
                "Choose an available local adhan file.",
                "اختر ملف أذان متاحًا على الجهاز.",
            ),
            "File audio tidak dapat dibuka. Pilih file audio lain." => (
                "Couldn’t open this audio file. Choose another file.",
                "تعذر فتح الملف الصوتي. اختر ملفًا آخر.",
            ),
            "Audio gagal diputar." => ("Audio playback failed.", "تعذر تشغيل الصوت."),
            "Suara sistem tidak tersedia." => {
                ("System sound is unavailable.", "صوت النظام غير متاح.")
            }
            "Memutar audio." => ("Playing audio.", "جارٍ تشغيل الصوت."),
            "Pemutaran dihentikan." => ("Playback stopped.", "توقف تشغيل الصوت."),
            "Mode senyap aktif." => ("Silent mode is on.", "الوضع الصامت مفعّل."),
            "Sistem" => ("System", "النظام"),
            "Buka saat login" => ("Open at login", "فتح عند تسجيل الدخول"),
            "Notifikasi" => ("Notifications", "الإشعارات"),
            "Memeriksa izin macOS…" => {
                ("Checking macOS permissions…", "جارٍ التحقق من أذونات macOS…")
            }
            "Izinkan" => ("Allow", "سماح"),
            "Tes" => ("Test", "اختبار"),
            "Sumber: JadwalSholat.org" => ("Source: JadwalSholat.org", "المصدر: JadwalSholat.org"),
            "Lihat jadwal" => ("Schedule", "الجدول"),
            "Terapkan" => ("Apply", "تطبيق"),
            "Jalankan dari WaktuSholat.app" => ("Open WaktuSholat.app", "افتح WaktuSholat.app"),
            "Aktifkan WaktuSholat di Pengaturan Sistem → Notifikasi." => (
                "Enable WaktuSholat in System Settings → Notifications.",
                "فعّل WaktuSholat في إعدادات النظام ← الإشعارات.",
            ),
            "Izinkan notifikasi di macOS terlebih dahulu." => (
                "Allow notifications in macOS first.",
                "اسمح بالإشعارات في macOS أولًا.",
            ),
            "Notifikasi tes berhasil." => {
                ("Test notification received.", "تم استلام الإشعار التجريبي.")
            }
            "Notifikasi tes dikirim." => ("Test notification sent.", "تم إرسال الإشعار التجريبي."),
            "Gagal meminta izin notifikasi macOS." => (
                "Couldn’t request notification permission.",
                "تعذر طلب إذن الإشعارات.",
            ),
            "Diizinkan" => ("Allowed", "مسموح"),
            "Diizinkan · suara macOS mati" => {
                ("Allowed · macOS sounds off", "مسموح · صوت macOS مغلق")
            }
            "Diizinkan tanpa bunyi" => ("Allowed silently", "مسموح بصمت"),
            "Diblokir di Pengaturan Sistem" => {
                ("Blocked in System Settings", "محظور في إعدادات النظام")
            }
            "Belum diizinkan · klik Izinkan" => {
                ("Not enabled · click Allow", "غير مفعّل · اضغط على سماح")
            }
            "Notifikasi gagal" => ("Notification failed", "تعذر إرسال الإشعار"),
            "Aktifkan WaktuSholat di Pengaturan Sistem → Item Masuk." => (
                "Enable WaktuSholat in System Settings → Login Items.",
                "فعّل WaktuSholat في إعدادات النظام ← عناصر الدخول.",
            ),
            "Periksa WaktuSholat di Pengaturan Sistem → Item Masuk." => (
                "Check WaktuSholat in System Settings → Login Items.",
                "تحقق من WaktuSholat في إعدادات النظام ← عناصر الدخول.",
            ),
            "Gagal mengubah Buka saat login" => (
                "Couldn’t update Open at Login",
                "تعذر تغيير الفتح عند تسجيل الدخول",
            ),
            "Pilih kota dari katalog sumber yang tersedia." => {
                ("Select a city from the list.", "اختر مدينة من القائمة.")
            }
            "Pengaturan gagal disimpan" => ("Couldn’t save settings", "تعذر حفظ الإعدادات"),
            "Pengaturan disimpan." => ("Settings saved.", "تم حفظ الإعدادات."),
            "Hari sebelumnya" => ("Previous day", "اليوم السابق"),
            "Hari ini" => ("Today", "اليوم"),
            "Hari berikutnya" => ("Next day", "اليوم التالي"),
            "Pilih tanggal jadwal" => ("Select a date", "اختر تاريخًا"),
            "JADWAL TIDAK TERSEDIA" => ("SCHEDULE UNAVAILABLE", "الجدول غير متاح"),
            "SEBENTAR LAGI" => ("UP NEXT", "قريبًا"),
            "Berikutnya" => ("Next", "التالي"),
            "Tandai" => ("Mark", "تحديد"),
            "Ditandai" => ("Marked", "تم التحديد"),
            "Belum ditandai" => ("Not marked", "غير محدد"),
            "Tanda sholat gagal disimpan" => ("Couldn’t save prayer mark", "تعذر حفظ علامة الصلاة"),
            "Perbarui jadwal" => ("Refresh schedule", "تحديث الجدول"),
            "Belum sinkron" => ("Not synced", "لم تتم المزامنة"),
            "Sematkan" => ("Pin", "تثبيت"),
            "Keluar dari WaktuSholat" => ("Quit WaktuSholat", "إنهاء WaktuSholat"),
            "Kembali ke hitung mundur" => ("Back to countdown", "العودة إلى العد التنازلي"),
            "memperbarui" => ("updating", "جارٍ التحديث"),
            "offline" => ("offline", "بلا اتصال"),
            "cache lokal" => ("cached", "محفوظ محليًا"),
            "Memperbarui…" => ("Updating…", "جارٍ التحديث…"),
            "Jadwal tidak tersedia" => ("Schedule unavailable", "الجدول غير متاح"),
            "Cache lokal" => ("Local cache", "نسخة محلية"),
            "Tunggu 60 detik sebelum memperbarui" => (
                "Wait 60 seconds before refreshing",
                "انتظر ٦٠ ثانية قبل التحديث",
            ),
            "Memperbarui jadwal…" => ("Refreshing schedule…", "جارٍ تحديث الجدول…"),
            "Tersinkron" => ("Synced", "تمت المزامنة"),
            "Jadwal tersedia; cache gagal disimpan" => (
                "Schedule loaded but couldn’t save cache",
                "تم تحميل الجدول وتعذر حفظه محليًا",
            ),
            "Offline / gagal memperbarui; menggunakan cache jika tersedia" => (
                "Refresh failed. Using cached times if available.",
                "تعذر التحديث. سيتم استخدام الأوقات المحفوظة إن توفرت.",
            ),
            "Sinkron" => ("Last sync", "آخر مزامنة"),
            " · usang" => (" · outdated", " · قديم"),
            "Belum pernah sinkron" => ("Never synced", "لم تتم المزامنة بعد"),
            "WaktuSholat — buka jadwal" => {
                ("WaktuSholat — open schedule", "WaktuSholat — فتح الجدول")
            }
            "WaktuSholat — jadwal sholat" => {
                ("WaktuSholat — prayer times", "WaktuSholat — مواقيت الصلاة")
            }
            "Hentikan adzan" => ("Stop adhan", "إيقاف الأذان"),
            "Keluar" => ("Quit", "إنهاء"),
            "Edit" => ("Edit", "تحرير"),
            "Potong" => ("Cut", "قص"),
            "Salin" => ("Copy", "نسخ"),
            "Tempel" => ("Paste", "لصق"),
            "Pilih Semua" => ("Select All", "تحديد الكل"),
            _ => return original,
        };
        if self == Self::English { en } else { ar }
    }
    pub fn message(self, original: &str) -> String {
        if let Some((prefix, detail)) = original.split_once(": ") {
            return format!("{}: {detail}", self.text(prefix));
        }
        self.text(original).into()
    }
}
