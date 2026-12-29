package dev.veyra.client;
import android.app.NativeActivity;
import android.os.*;
import android.content.Intent;
import android.view.WindowManager;
import android.widget.Toast;
import java.io.*;
public class Main extends NativeActivity {
 public void onCreate(Bundle b){
   Bridge.main=this;
   super.onCreate(b);
   getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN | WindowManager.LayoutParams.FLAG_SECURE);
   android.view.View decor=getWindow().getDecorView();
   if(Build.VERSION.SDK_INT>=30){
     getWindow().setDecorFitsSystemWindows(false);
     decor.setOnApplyWindowInsetsListener((v,i)->{
       android.graphics.Insets bars=i.getInsets(android.view.WindowInsets.Type.systemBars()|
           android.view.WindowInsets.Type.displayCutout()|android.view.WindowInsets.Type.ime());
       Bridge.safe=((long)bars.left<<48)|((long)bars.top<<32)|((long)bars.right<<16)|bars.bottom;
       return i;
     });
     decor.requestApplyInsets();
   } else {
     Bridge.safe=0;
     getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
   }
 }
 @Override public void onResume(){super.onResume();Bridge.foreground(true);}
 @Override public void onPause(){Bridge.foreground(false);super.onPause();}
 public void onDestroy(){if(Bridge.main==this)Bridge.main=null;super.onDestroy();}
 public void onActivityResult(int code,int result,Intent i){
   super.onActivityResult(code,result,i);
   if(code!=31&&code!=32)return;
   byte[] output=Bridge.output;Bridge.output=null;
   if(result!=RESULT_OK||i==null||i.getData()==null)return;
   new Thread(()->{
     try{
       if(code==31){
         try(InputStream in=getContentResolver().openInputStream(i.getData());ByteArrayOutputStream buf=new ByteArrayOutputStream()){
           byte[] bytes=new byte[8192];int n;
           while((n=in.read(bytes))!=-1){if(buf.size()+n>16*1024*1024)throw new IOException();buf.write(bytes,0,n);}
           Bridge.file(buf.toByteArray());
         }
       }else{
         try(OutputStream out=getContentResolver().openOutputStream(i.getData(),"wt")){out.write(output);}
         msg("Файл сохранён");
       }
     }catch(Exception e){msg("Не удалось прочитать или сохранить файл");}
   }).start();
 }
 void msg(String s){runOnUiThread(()->Toast.makeText(this,s,Toast.LENGTH_SHORT).show());}
}
