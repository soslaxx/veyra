package dev.veyra.client;
import android.app.*;
import android.content.*;
import android.net.VpnService;
import android.os.Build;
import android.service.quicksettings.*;
public class SwitchTile extends TileService {
 static SwitchTile listening;
 public void onStartListening(){listening=this;refresh();}
 public void onStopListening(){if(listening==this)listening=null;}
 static void refresh(){
   SwitchTile s=listening;if(s==null)return;
   Tile t=s.getQsTile();if(t==null)return;
   t.setState(Tunnel.live?Tile.STATE_ACTIVE:Tile.STATE_INACTIVE);
   if(Build.VERSION.SDK_INT>=29)t.setSubtitle(Tunnel.live?"Включён":Tunnel.running?"Подключение":"Выключен");
   t.setLabel("Veyra VPN"); t.updateTile();
 }
 public void onClick(){
   if(isLocked())unlockAndRun(this::toggle);else toggle();
 }
 void toggle(){
   if(Tunnel.running){Bridge.stop();return;}
   if(VpnService.prepare(this)==null){
     Bridge.arm();
     try{startForegroundService(new Intent(this,Tunnel.class).putExtra("tile",true));return;}catch(IllegalStateException ignored){}
   }
   Intent i=new Intent(this,Consent.class).putExtra("tile",true).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
   if(Build.VERSION.SDK_INT>=34)startActivityAndCollapse(PendingIntent.getActivity(this,7,i,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT));
   else startActivityAndCollapse(i);
 }
}
