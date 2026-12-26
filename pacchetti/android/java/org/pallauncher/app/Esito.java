package org.pallauncher.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/** Riceve da Android com'è finita un'installazione o una rimozione. */
public class Esito extends BroadcastReceiver {
    private static final LinkedBlockingQueue<String> CODA = new LinkedBlockingQueue<>();

    static void svuota() { CODA.clear(); }

    static String aspetta() throws InterruptedException {
        String r = CODA.poll(10, TimeUnit.MINUTES);
        return r == null ? "annullato" : r;
    }

    @SuppressWarnings("deprecation")
    @Override public void onReceive(Context c, Intent i) {
        int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent domanda = i.getParcelableExtra(Intent.EXTRA_INTENT);
            Attivita a = Attivita.aperta;
            if (a != null && domanda != null) a.startActivity(domanda); else CODA.offer("annullato");
        } else if (s == PackageInstaller.STATUS_SUCCESS) {
            CODA.offer("");
        } else if (s == PackageInstaller.STATUS_FAILURE_ABORTED) {
            CODA.offer("annullato");
        } else if (s == PackageInstaller.STATUS_FAILURE_CONFLICT) {
            CODA.offer("Quella che hai è firmata in un altro modo: disinstallala e riprova.");
        } else if (s == PackageInstaller.STATUS_FAILURE_INCOMPATIBLE) {
            CODA.offer("Non è compatibile con questo telefono.");
        } else if (s == PackageInstaller.STATUS_FAILURE_STORAGE) {
            CODA.offer("Non c'è abbastanza spazio.");
        } else {
            CODA.offer("Android non ci è riuscito: " + i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        }
    }
}
