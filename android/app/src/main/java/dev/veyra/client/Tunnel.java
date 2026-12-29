package dev.veyra.client;
import android.app.*;
import android.content.*;
import android.net.VpnService;
import android.os.*;
import android.widget.Toast;
public class Tunnel extends VpnService {
 static volatile boolean running,live;
 private native boolean runVpn(boolean tile);
 final Handler ui=new Handler(Looper.getMainLooper());
 int openTun(int mtu)throws Exception{
   Builder builder=new Builder().setSession("Veyra").setMtu(mtu)
    .addAddress("172.19.0.1",30).addAddress("fdfe:dcba:9876::1",126)
    .addDnsServer("172.19.0.2").addDnsServer("fdfe:dcba:9876::2")
    .addRoute("0.0.0.0",0).addRoute("::",0); 
   AppPicker.apply(this,builder);
   ParcelFileDescriptor p=builder.establish();
   return p==null?-1:p.detachFd();
 }
 void ready(){ui.post(()->{if(running){live=true;SwitchTile.refresh();display();}});}
 void display(){
   NotificationManager m=getSystemService(NotificationManager.class);
   m.createNotificationChannel(new NotificationChannel("vpn","VPN",NotificationManager.IMPORTANCE_LOW));
   PendingIntent stop=PendingIntent.getService(this,1,new Intent(this,Tunnel.class).setAction("stop"),PendingIntent.FLAG_IMMUTABLE);
   PendingIntent open=PendingIntent.getActivity(this,2,new Intent(this,Main.class),PendingIntent.FLAG_IMMUTABLE);
   startForeground(1,new Notification.Builder(this,"vpn").setSmallIcon(R.drawable.tile)
     .setContentTitle("Veyra VPN").setContentText(live?"Туннель активен":"Подключение…")
     .setOngoing(true).setContentIntent(open).addAction(new Notification.Action.Builder(null,"Отключить",stop).build()).build());
 }
 public int onStartCommand(Intent i,int flags,int id){
   if(i==null||"stop".equals(i.getAction())){Bridge.stop();if(!running)stopSelf();return START_NOT_STICKY;}
   if(running)return START_NOT_STICKY;
   running=true;display();SwitchTile.refresh();
   new Thread(()->{
     boolean success=runVpn(i.getBooleanExtra("tile",false));
     ui.post(()->{
       running=live=false;SwitchTile.refresh();stopForeground(STOP_FOREGROUND_REMOVE);stopSelf();
       if(!success)Toast.makeText(this,"Откройте Veyra и проверьте выбранный сервер",Toast.LENGTH_LONG).show();
     });
   },"veyra-vpn").start();
   return START_NOT_STICKY;
 }
 public void onRevoke(){Bridge.stop();}
 public void onDestroy(){if(running)Bridge.stop();super.onDestroy();}
}
