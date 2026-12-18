use objc2_service_management::{SMAppService, SMAppServiceStatus as Status};

pub fn status() -> Status {
    unsafe { SMAppService::mainAppService().status() }
}

pub fn enabled() -> bool {
    status() == Status::Enabled
}

// Only a change made in this settings window should modify the system login item.
pub fn apply(initial: bool, requested: bool) -> Result<bool, String> {
    let service = unsafe { SMAppService::mainAppService() };
    let current = status();
    if initial == requested || (current == Status::Enabled) == requested {
        return Ok(current == Status::Enabled);
    }
    if requested && current == Status::RequiresApproval {
        return Err("Aktifkan WaktuSholat di Pengaturan Sistem → Item Masuk.".into());
    }
    let result = unsafe {
        if requested {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    let actual = status();
    if actual == Status::RequiresApproval {
        return Err("Aktifkan WaktuSholat di Pengaturan Sistem → Item Masuk.".into());
    }
    if let Err(error) = result {
        return Err(format!(
            "Gagal mengubah Buka saat login: {}",
            error.localizedDescription()
        ));
    }
    if (actual == Status::Enabled) != requested {
        return Err("Periksa WaktuSholat di Pengaturan Sistem → Item Masuk.".into());
    }
    Ok(requested)
}
