package com.wingerdash.launcher;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/**
 * Приёмник статуса установки APK через PackageInstaller.
 * При статусе STATUS_PENDING_USER_ACTION показывает системный диалог подтверждения.
 */
public class InstallReceiver extends BroadcastReceiver {
    public static final int NONE = 999;
    private static volatile int lastStatus = NONE;
    private static volatile String lastMessage = "";

    public static void reset() {
        lastStatus = NONE;
        lastMessage = "";
    }

    public static int status() {
        return lastStatus;
    }

    public static String message() {
        return lastMessage;
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) {
            return;
        }
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, NONE);
        String msg = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
        lastStatus = status;
        lastMessage = msg == null ? "" : msg;
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null) {
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                try {
                    context.startActivity(confirm);
                } catch (Exception ignored) {
                }
            }
        } else if (status == PackageInstaller.STATUS_SUCCESS || status == PackageInstaller.STATUS_FAILURE) {
            // Возвращаем пользователя в лаунчер: после установки игры он сам запустит игру,
            // а после обновления откроется новая версия лаунчера.
            try {
                Intent launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
                if (launch != null) {
                    launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
                    context.startActivity(launch);
                }
            } catch (Exception ignored) {
            }
        }
    }
}
