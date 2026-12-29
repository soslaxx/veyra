package dev.veyra.client;
import android.app.Activity;
import android.content.Intent;
import android.net.VpnService;
import android.os.*;
public class Consent extends Activity {
 public void onCreate(Bundle b){
   super.onCreate(b);if(b!=null)return;
   Intent ask=VpnService.prepare(this);
   if(ask==null)notifyPermission();else startActivityForResult(ask,1);
 }
 public void onActivityResult(int code,int result,Intent data){
   if(code==1&&result==RESULT_OK)notifyPermission();else{Bridge.cancel();finish();}
 }
 void notifyPermission(){
   if(Build.VERSION.SDK_INT>=33&&checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)!=0&&!getPreferences(0).getBoolean("asked",false)){
     getPreferences(0).edit().putBoolean("asked",true).apply();
     requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS},2);
   }else launch();
 }
 public void onRequestPermissionsResult(int code,String[] p,int[] grants){
   super.onRequestPermissionsResult(code,p,grants);
   if(code==2)launch();
 }
 void launch(){
   boolean tile=getIntent().getBooleanExtra("tile",false);
   if(tile)Bridge.arm();
   try{startForegroundService(new Intent(this,Tunnel.class).putExtra("tile",tile));}catch(Exception e){Bridge.cancel();}
   finish();
 }
}
