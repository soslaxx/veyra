package dev.veyra.client;
import android.app.*;
import android.content.*;
import android.graphics.drawable.Icon;
import android.os.*;
import android.security.keystore.*;
import android.widget.Toast;
import java.security.*;
import java.util.Arrays;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;

public class Bridge extends Application {
 static {System.loadLibrary("veyra_ui");}
 static volatile Main main;
 static volatile long safe;
 long safeArea(){return safe;}
 void chooseApps(){Main m=main;if(m!=null)m.runOnUiThread(()->AppPicker.show(m));}
 String appSummary(){return AppPicker.summary(this);}
 static volatile byte[] output;
 native void init();
 static native void cancel();
 static native void stop();
 static native void arm();
 static native void foreground(boolean visible);
 static native void file(byte[] bytes);
 public void onCreate(){super.onCreate();init();}
 String dataPath(){return getNoBackupFilesDir().getAbsolutePath();}
 String nativePath(){return getApplicationInfo().nativeLibraryDir;}
 String paste(){
   ClipboardManager cb=getSystemService(ClipboardManager.class);
   ClipData data=cb.getPrimaryClip();
   if(data==null||data.getItemCount()==0)return "";
   CharSequence text=data.getItemAt(0).getText();
   return text==null?"":text.toString();
 }
 synchronized byte[] crypt(byte[] input,boolean seal)throws Exception{
   String name="veyra.vault.1";
   KeyStore ks=KeyStore.getInstance("AndroidKeyStore");ks.load(null);
   Key key=ks.getKey(name,null);
   if(key==null && seal){
     KeyGenerator gen=KeyGenerator.getInstance("AES","AndroidKeyStore");
     gen.init(new KeyGenParameterSpec.Builder(name,KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT)
       .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setKeySize(256)
       .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
     key=gen.generateKey();
   }
   Cipher c=Cipher.getInstance("AES/GCM/NoPadding");
   if(seal){
     c.init(Cipher.ENCRYPT_MODE,key);
     byte[] iv=c.getIV(), msg=c.doFinal(input);
     if(iv.length!=12)throw new GeneralSecurityException();
     byte[] data=Arrays.copyOf(iv,12+msg.length);System.arraycopy(msg,0,data,12,msg.length);return data;
   }
   c.init(Cipher.DECRYPT_MODE,key,new GCMParameterSpec(128,input,0,12));
   return c.doFinal(input,12,input.length-12);
 }
 void requestVpn(){Main a=main;a.runOnUiThread(()->a.startActivity(new Intent(a,Consent.class)));}
 void openFile(){Main a=main;a.runOnUiThread(()->a.startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE),31));}
 void exportFile(String name,byte[] bytes){Main a=main;output=bytes;
   a.runOnUiThread(()->a.startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/octet-stream").addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_TITLE,name),32));
 }
 void addTile(){Main a=main;a.runOnUiThread(()->{
   if(Build.VERSION.SDK_INT>=33)a.getSystemService(StatusBarManager.class).requestAddTileService(new ComponentName(a,SwitchTile.class),"Veyra VPN",Icon.createWithResource(a,R.drawable.tile),getMainExecutor(),r->{
    if(r==StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ADDED||r==StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED)
      Toast.makeText(a,"Плитка Veyra VPN добавлена",Toast.LENGTH_SHORT).show();
   });
   else Toast.makeText(a,"Откройте шторку, нажмите карандаш и перетащите Veyra VPN",Toast.LENGTH_LONG).show();
 });}
}
