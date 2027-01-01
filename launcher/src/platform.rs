//! Платформенный слой Android: JNI-мост к Activity, PackageManager и PackageInstaller.

use std::path::PathBuf;
use std::sync::Arc;

use jni::objects::{GlobalRef, JObject, JString, JValue, JValueOwned};
use jni::{JNIEnv, JavaVM};
use winit::platform::android::activity::AndroidApp;

use crate::consts::*;
use crate::i18n::Lang;

const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
const FLAG_ACTIVITY_SINGLE_TOP: i32 = 0x2000_0000;
const FLAG_UPDATE_CURRENT: i32 = 0x0800_0000;
const FLAG_MUTABLE: i32 = 0x0200_0000;

/// Действие broadcast-приёмника результата установки (см. Java InstallReceiver).
pub const INSTALL_RESULT_ACTION: &str = "com.wingerdash.launcher.INSTALL_RESULT";
const RECEIVER_CLASS: &str = "com/wingerdash/launcher/InstallReceiver";
const RECEIVER_NOT_EXPORTED: i32 = 4;

/// Статус установки: успех (PackageInstaller.STATUS_SUCCESS).
pub const INSTALL_STATUS_SUCCESS: i32 = 0;
/// Статус установки: требуется подтверждение пользователя.
pub const INSTALL_STATUS_PENDING_USER_ACTION: i32 = -1;
pub const INSTALL_STATUS_NONE: i32 = 999;

pub struct Platform {
    app: AndroidApp,
    vm_ptr: usize,
    activity_ptr: usize,
    files_dir: PathBuf,
    work_dir: PathBuf,
    package: String,
    /// Глобальная ссылка на класс com.wingerdash.launcher.InstallReceiver,
    /// загруженный через ClassLoader активности.
    receiver_class: Option<GlobalRef>,
}

unsafe impl Send for Platform {}
unsafe impl Sync for Platform {}

fn clear_exc(env: &mut JNIEnv) {
    if let Ok(true) = env.exception_check() {
        let _ = env.exception_clear();
    }
}

/// Забирает текст Java-исключения (и очищает его), чтобы показать понятную ошибку.
fn take_exception(env: &mut JNIEnv) -> Option<String> {
    if let Ok(true) = env.exception_check() {
        let exc = env.exception_occurred().ok();
        let _ = env.exception_clear();
        if let Some(exc) = exc {
            let exc_obj = JObject::from(exc);
            if let Ok(JValueOwned::Object(o)) =
                env.call_method(&exc_obj, "toString", "()Ljava/lang/String;", &[])
            {
                let js = JString::from(o);
                let text = match env.get_string(&js) {
                    Ok(s) => s.to_str().unwrap_or("").trim().to_owned(),
                    Err(_) => String::new(),
                };
                if !text.is_empty() {
                    return Some(text);
                }
            }
            clear_exc(env);
        }
        return Some("Java exception".to_owned());
    }
    None
}

fn java_error(env: &mut JNIEnv, e: jni::errors::Error) -> String {
    take_exception(env).unwrap_or_else(|| format!("{e}"))
}

fn as_obj<'a>(v: JValueOwned<'a>) -> Result<JObject<'a>, String> {
    match v {
        JValueOwned::Object(o) => Ok(o),
        other => Err(trf!("ожидался объект Java, получено {other:?}", "expected a Java object, got {other:?}")),
    }
}

fn as_bool(v: JValueOwned<'_>) -> bool {
    matches!(v, JValueOwned::Bool(b) if b != 0)
}

fn as_int(v: JValueOwned) -> Result<i32, String> {
    match v {
        JValueOwned::Int(i) => Ok(i),
        other => Err(trf!("ожидалось число Java, получено {other:?}", "expected a Java integer, got {other:?}")),
    }
}

fn jstring<'a>(env: &mut JNIEnv<'a>, s: &str) -> Result<JString<'a>, String> {
    env.new_string(s).map_err(|e| format!("new_string: {e}"))
}

impl Platform {
    pub fn new(app: AndroidApp) -> Arc<Self> {
        let vm_ptr = app.vm_as_ptr() as usize;
        let activity_ptr = app.activity_as_ptr() as usize;
        let files_dir = app
            .internal_data_path()
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
        let work_dir = app
            .external_data_path()
            .or_else(|| app.internal_data_path())
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
        let mut platform = Self {
            app,
            vm_ptr,
            activity_ptr,
            files_dir,
            work_dir,
            package: "com.wingerdash.launcher".to_owned(),
            receiver_class: None,
        };
        if let Some(pkg) = platform.query_package_name() {
            platform.package = pkg;
        }
        platform.receiver_class = platform.load_app_class(RECEIVER_CLASS);
        platform.register_receiver();
        Arc::new(platform)
    }

    /// Загружает класс приложения через ClassLoader активности.
    /// `FindClass` из нативного потока видит только системные классы, поэтому классы
    /// из `classes.dex` загружаются именно так.
    fn load_app_class(&self, class_name: &str) -> Option<GlobalRef> {
        let dotted = class_name.replace('/', ".");
        self.with_env(|env, activity| {
            let loader = env
                .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
                .map_err(|e| format!("getClassLoader: {e}"))?;
            let loader = as_obj(loader)?;
            let jname = jstring(env, &dotted)?;
            let cls = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&jname)],
                )
                .map_err(|e| format!("loadClass({dotted}): {e}"))?;
            let cls = as_obj(cls)?;
            let global = env
                .new_global_ref(&cls)
                .map_err(|e| format!("new_global_ref: {e}"))?;
            Ok(global)
        })
        .ok()
    }

    fn query_package_name(&self) -> Option<String> {
        self.with_env(|env, activity| {
            let name = env
                .call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])
                .map_err(|e| format!("getPackageName: {e}"))?;
            let s = as_obj(name)?;
            let js = JString::from(s);
            env.get_string(&js)
                .map(|js| js.to_str().unwrap_or("").to_owned())
                .map_err(|e| format!("get_string: {e}"))
        })
        .ok()
    }

    fn language_file(&self) -> PathBuf {
        self.files_dir.join("language")
    }

    /// Язык, выбранный в настройках, а если его не выбирали — язык системы.
    pub fn saved_language(&self) -> Lang {
        std::fs::read_to_string(self.language_file())
            .ok()
            .and_then(|code| Lang::from_code(code.trim()))
            .unwrap_or_else(|| Lang::for_system(&self.system_language().unwrap_or_default()))
    }

    pub fn save_language(&self, lang: Lang) {
        let _ = std::fs::write(self.language_file(), lang.code());
    }

    /// Код языка системы, например "ru" (Locale.getDefault().getLanguage()).
    fn system_language(&self) -> Result<String, String> {
        self.with_env(|env, _activity| {
            let locale = env
                .call_static_method(
                    "java/util/Locale",
                    "getDefault",
                    "()Ljava/util/Locale;",
                    &[],
                )
                .map_err(|e| format!("Locale.getDefault: {e}"))?;
            let locale = as_obj(locale)?;
            let code = env
                .call_method(&locale, "getLanguage", "()Ljava/lang/String;", &[])
                .map_err(|e| format!("getLanguage: {e}"))?;
            let js = JString::from(as_obj(code)?);
            let text = env
                .get_string(&js)
                .map(|s| s.to_str().unwrap_or("").to_owned())
                .map_err(|e| format!("get_string: {e}"));
            text
        })
    }

    pub fn files_dir(&self) -> &PathBuf {
        &self.files_dir
    }

    pub fn work_dir(&self) -> &PathBuf {
        &self.work_dir
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn sdk_version(&self) -> i32 {
        AndroidApp::sdk_version()
    }

    fn with_env<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        let vm = unsafe { JavaVM::from_raw(self.vm_ptr as *mut jni::sys::JavaVM) }
            .map_err(|e| format!("JavaVM::from_raw: {e}"))?;
        let mut guard = vm
            .attach_current_thread()
            .map_err(|e| format!("attach_current_thread: {e}"))?;
        let env: &mut JNIEnv = &mut guard;
        let activity = unsafe {
            JObject::from_raw(self.activity_ptr as *mut std::ffi::c_void as jni::sys::jobject)
        };
        let out = f(env, &activity);
        if out.is_err() {
            // Не оставляем «висящее» Java-исключение на потоке: иначе последующие JNI-вызовы
            // (в том числе внутри winit/eframe на потоке android_main) завершаются сбоем.
            clear_exc(env);
        }
        std::mem::forget(activity);
        out
    }

    /// Регистрирует приёмник результата установки PackageInstaller.
    fn register_receiver(&self) {
        let Some(class) = self.receiver_class.as_ref() else {
            eprintln!("[wdps] класс InstallReceiver не загружен (проверьте hasCode и classes.dex)");
            return;
        };
        let res = self.with_env(|env, activity| {
            let receiver = env
                .new_object(class, "()V", &[])
                .map_err(|e| format!("InstallReceiver: {e}"))?;
            let action = jstring(env, INSTALL_RESULT_ACTION)?;
            let filter = env
                .new_object(
                    "android/content/IntentFilter",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&action)],
                )
                .map_err(|e| format!("IntentFilter: {e}"))?;
            if self.sdk_version() >= 33 {
                let _ = env.call_method(
                    activity,
                    "registerReceiver",
                    "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;I)Landroid/content/Intent;",
                    &[
                        JValue::Object(&receiver),
                        JValue::Object(&filter),
                        JValue::Int(RECEIVER_NOT_EXPORTED),
                    ],
                );
            } else {
                let _ = env.call_method(
                    activity,
                    "registerReceiver",
                    "(Landroid/content/BroadcastReceiver;Landroid/content/IntentFilter;)Landroid/content/Intent;",
                    &[JValue::Object(&receiver), JValue::Object(&filter)],
                );
            }
            clear_exc(env);
            Ok(())
        });
        if let Err(e) = res {
            eprintln!("[wdps] register_receiver: {e}");
        }
    }

    /// Проверяет, установлен ли пакет.
    pub fn is_package_installed(&self, pkg: &str) -> bool {
        let pkg = pkg.to_owned();
        self.with_env(|env, activity| {
            let pm = env
                .call_method(
                    activity,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )
                .map_err(|e| format!("getPackageManager: {e}"))?;
            let pm = as_obj(pm)?;
            let jpkg = jstring(env, &pkg)?;
            match env.call_method(
                &pm,
                "getPackageInfo",
                "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;",
                &[JValue::Object(&jpkg), JValue::Int(0)],
            ) {
                Ok(_) => Ok(true),
                Err(_) => {
                    clear_exc(env);
                    Ok(false)
                }
            }
        })
        .unwrap_or(false)
    }

    pub fn is_game_installed(&self) -> bool {
        self.is_package_installed(GAME_PACKAGE)
    }

    /// Разрешена ли установка приложений из этого приложения (Android 8+).
    pub fn can_request_package_installs(&self) -> bool {
        self.with_env(|env, _activity| {
            let cls = env
                .find_class("android/provider/Settings")
                .map_err(|e| format!("Settings: {e}"))?;
            let res = env.call_static_method(cls, "canRequestPackageInstalls", "()Z", &[]);
            match res {
                Ok(v) => Ok(as_bool(v)),
                Err(_) => {
                    clear_exc(env);
                    Ok(true)
                }
            }
        })
        .unwrap_or(true)
    }

    /// Проверяет, выдан ли лаунчеру доступ к хранилищу устройства (Android 11+).
    pub fn has_storage_permission(&self) -> bool {
        if self.sdk_version() < 30 {
            return true;
        }
        self.with_env(|env, _activity| {
            let cls = env
                .find_class("android/os/Environment")
                .map_err(|e| format!("Environment: {e}"))?;
            let res = env.call_static_method(cls, "isExternalStorageManager", "()Z", &[]);
            match res {
                Ok(v) => Ok(as_bool(v)),
                Err(_) => {
                    clear_exc(env);
                    Ok(false)
                }
            }
        })
        .unwrap_or(false)
    }

    /// Открывает системный запрос разрешения доступа к хранилищу (Android 11+),
    /// чтобы после скачивания APK лаунчер мог открыть установщик.
    pub fn ensure_storage_permission(&self) {
        if self.sdk_version() < 30 || self.has_storage_permission() {
            return;
        }
        let pkg = self.package.clone();
        let opened = self.with_env(move |env, activity| {
            let action = jstring(env, "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
            let uri_s = jstring(env, &format!("package:{pkg}"))?;
            let uri_cls = env
                .find_class("android/net/Uri")
                .map_err(|e| format!("Uri: {e}"))?;
            let uri = env
                .call_static_method(
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&uri_s)],
                )
                .map_err(|e| format!("Uri.parse: {e}"))?;
            let uri = as_obj(uri)?;
            let intent = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )
                .map_err(|e| format!("Intent: {e}"))?;
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
            )
            .ok();
            env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            )
            .map_err(|e| format!("startActivity: {e}"))?;
            Ok(())
        });
        if opened.is_err() {
            // Запасной вариант — общий экран «Доступ ко всем файлам».
            let _ = self.with_env(|env, activity| {
                let action = jstring(env, "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION")?;
                let intent = env
                    .new_object(
                        "android/content/Intent",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&action)],
                    )
                    .map_err(|e| format!("Intent: {e}"))?;
                env.call_method(
                    &intent,
                    "addFlags",
                    "(I)Landroid/content/Intent;",
                    &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
                )
                .ok();
                env.call_method(
                    activity,
                    "startActivity",
                    "(Landroid/content/Intent;)V",
                    &[JValue::Object(&intent)],
                )
                .map_err(|e| format!("startActivity: {e}"))?;
                Ok(())
            });
        }
    }

    /// Открывает системные настройки «Установка неизвестных приложений» для лаунчера.
    pub fn open_install_permission_settings(&self) {
        let pkg = self.package.clone();
        let _ = self.with_env(|env, activity| {
            let action = jstring(env, "android.settings.MANAGE_UNKNOWN_APP_SOURCES")?;
            let uri_s = jstring(env, &format!("package:{pkg}"))?;
            let uri_cls = env
                .find_class("android/net/Uri")
                .map_err(|e| format!("Uri: {e}"))?;
            let uri = env
                .call_static_method(
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&uri_s)],
                )
                .map_err(|e| format!("Uri.parse: {e}"))?;
            let uri = as_obj(uri)?;
            let intent = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )
                .map_err(|e| format!("Intent: {e}"))?;
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
            )
            .ok();
            env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            )
            .map_err(|e| format!("startActivity: {e}"))?;
            Ok(())
        });
    }

    /// Открывает ссылку в браузере / приложении.
    pub fn open_url(&self, url: &str) {
        let url = url.to_owned();
        let _ = self.with_env(|env, activity| {
            let action = jstring(env, "android.intent.action.VIEW")?;
            let uri_s = jstring(env, &url)?;
            let uri_cls = env
                .find_class("android/net/Uri")
                .map_err(|e| format!("Uri: {e}"))?;
            let uri = env
                .call_static_method(
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&uri_s)],
                )
                .map_err(|e| format!("Uri.parse: {e}"))?;
            let uri = as_obj(uri)?;
            let intent = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )
                .map_err(|e| format!("Intent: {e}"))?;
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
            )
            .ok();
            env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            )
            .map_err(|e| format!("startActivity: {e}"))?;
            Ok(())
        });
    }

    /// Запускает игру. Если у APK нет категории LAUNCHER — используется явный компонент.
    pub fn launch_game(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            let pm = env
                .call_method(
                    activity,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )
                .map_err(|e| format!("getPackageManager: {e}"))?;
            let pm = as_obj(pm)?;
            let jpkg = jstring(env, GAME_PACKAGE)?;
            let launch = env.call_method(
                &pm,
                "getLaunchIntentForPackage",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&jpkg)],
            );
            let existing = match launch {
                Ok(JValueOwned::Object(o)) if !o.as_raw().is_null() => Some(o),
                Ok(_) => None,
                Err(_) => {
                    clear_exc(env);
                    None
                }
            };
            let intent = match existing {
                Some(i) => i,
                None => {
                    let i = env
                        .new_object("android/content/Intent", "()V", &[])
                        .map_err(|e| format!("Intent: {e}"))?;
                    let pkg = jstring(env, GAME_PACKAGE)?;
                    let cls = jstring(env, GAME_ACTIVITY)?;
                    env.call_method(
                        &i,
                        "setClassName",
                        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
                        &[JValue::Object(&pkg), JValue::Object(&cls)],
                    )
                    .map_err(|e| format!("setClassName: {e}"))?;
                    i
                }
            };
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_SINGLE_TOP)],
            )
            .map_err(|e| format!("addFlags: {e}"))?;
            let res = env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            );
            match res {
                Ok(_) => Ok(()),
                Err(e) => {
                    clear_exc(env);
                    Err(trf!("не удалось запустить игру: {e}", "could not start the game: {e}"))
                }
            }
        })
    }

    /// Пытается остановить игру (завершает фоновые процессы пакета).
    pub fn stop_game(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            let svc = jstring(env, "activity")?;
            let am = env
                .call_method(
                    activity,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&svc)],
                )
                .map_err(|e| format!("getSystemService: {e}"))?;
            let am = as_obj(am)?;
            let jpkg = jstring(env, GAME_PACKAGE)?;
            let _ = env.call_method(
                &am,
                "killBackgroundProcesses",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jpkg)],
            );
            clear_exc(env);
            Ok(())
        })
    }

    /// Запускает лучшее усилие по определению, запущена ли игра (список процессов).
    pub fn is_game_process_running(&self) -> bool {
        self.with_env(|env, activity| {
            let svc = jstring(env, "activity")?;
            let am = env
                .call_method(
                    activity,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&svc)],
                )
                .map_err(|e| format!("getSystemService: {e}"))?;
            let am = as_obj(am)?;
            let list = env.call_method(&am, "getRunningAppProcesses", "()Ljava/util/List;", &[]);
            let list = match list {
                Ok(v) => match as_obj(v) {
                    Ok(o) => o,
                    Err(_) => return Ok(false),
                },
                Err(_) => {
                    clear_exc(env);
                    return Ok(false);
                }
            };
            if list.as_raw().is_null() {
                return Ok(false);
            }
            let size = env
                .call_method(&list, "size", "()I", &[])
                .map_err(|e| format!("List.size: {e}"))?;
            let size = as_int(size)?;
            for i in 0..size {
                let item = env
                    .call_method(&list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(i)])
                    .map_err(|e| format!("List.get: {e}"))?;
                let item = match as_obj(item) {
                    Ok(o) => o,
                    Err(_) => continue,
                };
                let name = env.get_field(&item, "processName", "Ljava/lang/String;");
                let name = match name {
                    Ok(JValueOwned::Object(o)) if !o.as_raw().is_null() => o,
                    _ => {
                        clear_exc(env);
                        continue;
                    }
                };
                let js = JString::from(name);
                let value = env
                    .get_string(&js)
                    .map(|s| s.to_str().unwrap_or("").to_owned())
                    .ok();
                if let Some(s) = value {
                    if s == GAME_PACKAGE || s.starts_with(&format!("{GAME_PACKAGE}:")) {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        })
        .unwrap_or(false)
    }

    /// Открывает системный диалог удаления игры.
    pub fn uninstall_game(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            let action = jstring(env, "android.intent.action.DELETE")?;
            let uri_s = jstring(env, &format!("package:{GAME_PACKAGE}"))?;
            let uri_cls = env
                .find_class("android/net/Uri")
                .map_err(|e| format!("Uri: {e}"))?;
            let uri = env
                .call_static_method(
                    uri_cls,
                    "parse",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&uri_s)],
                )
                .map_err(|e| format!("Uri.parse: {e}"))?;
            let uri = as_obj(uri)?;
            let intent = env
                .new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )
                .map_err(|e| format!("Intent: {e}"))?;
            env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
            )
            .ok();
            let res = env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            );
            match res {
                Ok(_) => Ok(()),
                Err(e) => {
                    clear_exc(env);
                    Err(trf!("не удалось открыть удаление игры: {e}", "could not open the game uninstaller: {e}"))
                }
            }
        })
    }

    /// Сбрасывает статус установки перед новой сессией PackageInstaller.
    pub fn reset_install_status(&self) {
        let Some(class) = self.receiver_class.as_ref() else {
            return;
        };
        let _ = self.with_env(|env, _activity| {
            let _ = env.call_static_method(class, "reset", "()V", &[]);
            clear_exc(env);
            Ok(())
        });
    }

    /// Последний статус установки из InstallReceiver (999 — ещё нет результата).
    pub fn install_status(&self) -> i32 {
        let Some(class) = self.receiver_class.as_ref() else {
            return INSTALL_STATUS_NONE;
        };
        self.with_env(|env, _activity| {
            let v = env
                .call_static_method(class, "status", "()I", &[])
                .map_err(|e| format!("status: {e}"))?;
            as_int(v)
        })
        .unwrap_or(INSTALL_STATUS_NONE)
    }

    /// Устанавливает APK через PackageInstaller (системный диалог подтверждения).
    pub fn install_apk(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::metadata(path)
            .map_err(|e| trf!("не удалось прочитать {}: {e}", "could not read {}: {e}", path.display()))?;
        self.reset_install_status();
        let path = path.to_path_buf();
        self.with_env(move |env, activity| {
            let pm = env
                .call_method(
                    activity,
                    "getPackageManager",
                    "()Landroid/content/pm/PackageManager;",
                    &[],
                )
                .map_err(|e| format!("getPackageManager: {e}"))?;
            let pm = as_obj(pm)?;
            let installer = env
                .call_method(&pm, "getPackageInstaller", "()Landroid/content/pm/PackageInstaller;", &[])
                .map_err(|e| format!("getPackageInstaller: {e}"))?;
            let installer = as_obj(installer)?;

            // MODE_FULL_INSTALL = 1
            let params = env
                .new_object(
                    "android/content/pm/PackageInstaller$SessionParams",
                    "(I)V",
                    &[JValue::Int(1)],
                )
                .map_err(|e| format!("SessionParams: {e}"))?;
            let session_id = env
                .call_method(&installer, "createSession", "(Landroid/content/pm/PackageInstaller$SessionParams;)I", &[JValue::Object(&params)])
                .map_err(|e| format!("createSession: {e}"))?;
            let session_id = as_int(session_id)?;

            let result = (|| -> Result<(), String> {
                let session = match env.call_method(
                    &installer,
                    "openSession",
                    "(I)Landroid/content/pm/PackageInstaller$Session;",
                    &[JValue::Int(session_id)],
                ) {
                    Ok(v) => v,
                    Err(e) => return Err(format!("openSession: {}", java_error(env, e))),
                };
                let session = as_obj(session)?;
                let base_name = jstring(env, "base.apk")?;
                // Публичный API PackageInstaller.Session.openWrite возвращает OutputStream
                // (не ParcelFileDescriptor), поэтому пишем APK через методы OutputStream.
                let stream = match env.call_method(
                    &session,
                    "openWrite",
                    "(Ljava/lang/String;JJ)Ljava/io/OutputStream;",
                    &[JValue::Object(&base_name), JValue::Long(0), JValue::Long(-1)],
                ) {
                    Ok(v) => v,
                    Err(e) => return Err(format!("openWrite: {}", java_error(env, e))),
                };
                let stream = as_obj(stream)?;
                let write_res = (|| -> Result<(), String> {
                    let mut src = std::fs::File::open(&path)
                        .map_err(|e| trf!("не удалось открыть APK: {e}", "could not open the APK: {e}"))?;
                    let mut buf = vec![0u8; 256 * 1024];
                    loop {
                        use std::io::Read as _;
                        let n = src
                            .read(&mut buf)
                            .map_err(|e| trf!("ошибка чтения APK: {e}", "APK read error: {e}"))?;
                        if n == 0 {
                            break;
                        }
                        let arr = env
                            .byte_array_from_slice(&buf[..n])
                            .map_err(|e| format!("byte_array: {e}"))?;
                        if let Err(e) = env.call_method(
                            &stream,
                            "write",
                            "([BII)V",
                            &[
                                JValue::Object(&arr),
                                JValue::Int(0),
                                JValue::Int(n as i32),
                            ],
                        ) {
                            let msg = java_error(env, e);
                            let _ = env.delete_local_ref(arr);
                            return Err(trf!("запись APK: {msg}", "writing the APK: {msg}"));
                        }
                        let _ = env.delete_local_ref(arr);
                    }
                    if let Err(e) = env.call_method(&stream, "flush", "()V", &[]) {
                        return Err(format!("flush: {}", java_error(env, e)));
                    }
                    if let Err(e) = env.call_method(&stream, "close", "()V", &[]) {
                        return Err(format!("close: {}", java_error(env, e)));
                    }
                    Ok(())
                })();
                if let Err(e) = write_res {
                    let _ = env.call_method(&stream, "close", "()V", &[]);
                    clear_exc(env);
                    return Err(e);
                }
                clear_exc(env);

                // PendingIntent на наш broadcast-приёмник.
                let action = jstring(env, INSTALL_RESULT_ACTION)?;
                let intent = env
                    .new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::Object(&action)])
                    .map_err(|e| format!("Intent: {e}"))?;
                let pkg = jstring(env, &self.package)?;
                env.call_method(&intent, "setPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::Object(&pkg)])
                    .map_err(|e| format!("Intent.setPackage: {e}"))?;
                let pi_cls = env
                    .find_class("android/app/PendingIntent")
                    .map_err(|e| format!("PendingIntent: {e}"))?;
                let pi = env
                    .call_static_method(
                        pi_cls,
                        "getBroadcast",
                        "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
                        &[
                            JValue::Object(activity),
                            JValue::Int(0),
                            JValue::Object(&intent),
                            JValue::Int(FLAG_UPDATE_CURRENT | FLAG_MUTABLE),
                        ],
                    )
                    .map_err(|e| format!("PendingIntent.getBroadcast: {e}"))?;
                let pi = as_obj(pi)?;

                env.call_method(&session, "commit", "(Landroid/content/IntentSender;)V", &[JValue::Object(&pi)])
                    .map_err(|e| format!("commit: {e}"))?;
                let _ = env.call_method(&session, "close", "()V", &[]);
                clear_exc(env);
                Ok(())
            })();

            if result.is_err() {
                let _ = env.call_method(
                    &installer,
                    "abandonSession",
                    "(I)V",
                    &[JValue::Int(session_id)],
                );
                clear_exc(env);
            }
            result
        })
    }

    /// Отменяет сессию установки (если пользователь нажал «Остановить»).
    pub fn abandon_session(&self, session_id: i32) {
        let _ = self.with_env(|env, activity| {
            let pm = env
                .call_method(activity, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])
                .map_err(|e| format!("getPackageManager: {e}"))?;
            let pm = as_obj(pm)?;
            let installer = env
                .call_method(&pm, "getPackageInstaller", "()Landroid/content/pm/PackageInstaller;", &[])
                .map_err(|e| format!("getPackageInstaller: {e}"))?;
            let installer = as_obj(installer)?;
            let _ = env.call_method(&installer, "abandonSession", "(I)V", &[JValue::Int(session_id)]);
            clear_exc(env);
            Ok(())
        });
    }
}
