package dev.veyra.client;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.net.VpnService;
import android.view.*;
import android.widget.*;
import java.util.*;

final class AppPicker {
    static SharedPreferences prefs(Context c){
        return c.getSharedPreferences("split",Context.MODE_PRIVATE);
    }
    static String summary(Context c){
        SharedPreferences p=prefs(c);
        int n=p.getStringSet("selected",Collections.emptySet()).size();
        switch(p.getInt("mode",0)){
            case 1:return "В обход VPN · "+n;
            case 2:return "Только через VPN · "+n;
            default:return "Все приложения";
        }
    }
    static void apply(Context context,VpnService.Builder b) throws Exception {
        SharedPreferences p=prefs(context);
        int mode=p.getInt("mode",0);
        if(mode!=2)b.addDisallowedApplication(context.getPackageName());
        if(mode==0)return;
        int valid=0;
        for(String pkg:p.getStringSet("selected",Collections.emptySet())){
            if(pkg.equals(context.getPackageName()))continue;
            try{
                if(mode==2)b.addAllowedApplication(pkg);
                else b.addDisallowedApplication(pkg);
                valid++;
            }catch(PackageManager.NameNotFoundException ignored){}
        }
        // An empty Android allowlist would otherwise capture every app.
        if(mode==2 && valid==0)throw new IllegalStateException("Нет выбранных приложений");
    }
    static void show(Main a){
        if(a.isFinishing()||a.isDestroyed())return;
        SharedPreferences p=prefs(a);
        HashSet<String> selected=new HashSet<>(p.getStringSet("selected",Collections.emptySet()));
        int pad=(int)(18*a.getResources().getDisplayMetrics().density);
        LinearLayout root=new LinearLayout(a);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(pad,pad/2,pad,0);
        Spinner mode=new Spinner(a);
        mode.setAdapter(new ArrayAdapter<String>(a,android.R.layout.simple_spinner_dropdown_item,
            new String[]{"Все приложения","Все, кроме выбранных","Только выбранные"}));
        mode.setSelection(p.getInt("mode",0));
        root.addView(mode,-1,pad*3);
        EditText search=new EditText(a);
        search.setSingleLine(true);
        search.setHint("Название или пакет");
        root.addView(search);
        TextView count=new TextView(a);
        root.addView(count);
        ListView list=new ListView(a);
        root.addView(list,new LinearLayout.LayoutParams(-1,0,1));
        ArrayList<String> shown=new ArrayList<>();
        Map<String,String> labels=new HashMap<>();
        BaseAdapter adapter=new BaseAdapter(){
            public int getCount(){return shown.size();}
            public Object getItem(int i){return shown.get(i);}
            public long getItemId(int i){return i;}
            public View getView(int i,View old,ViewGroup parent){
                CheckedTextView row=old==null?(CheckedTextView)LayoutInflater.from(a)
                    .inflate(android.R.layout.simple_list_item_multiple_choice,parent,false):(CheckedTextView)old;
                String pkg=shown.get(i);
                row.setText(labels.get(pkg)+"\n"+pkg);
                row.setTextSize(14);
                android.graphics.drawable.Drawable icon=null;
                try{
                    icon=a.getPackageManager().getApplicationIcon(pkg);
                    icon.setBounds(0,0,pad*2,pad*2);
                }catch(PackageManager.NameNotFoundException ignored){}
                row.setCompoundDrawables(icon,null,null,null);
                row.setCompoundDrawablePadding(pad/2);
                row.setChecked(selected.contains(pkg));
                row.setPadding(0,pad/2,0,pad/2);
                return row;
            }
        };
        list.setAdapter(adapter);
        Runnable update=()->{
            String q=search.getText().toString().toLowerCase(Locale.ROOT);
            shown.clear();
            for(String pkg:labels.keySet()){
                if((pkg+" "+labels.get(pkg)).toLowerCase(Locale.ROOT).contains(q))shown.add(pkg);
            }
            shown.sort(Comparator.comparing(pkg->labels.get(pkg),String.CASE_INSENSITIVE_ORDER));
            count.setText("Выбрано · "+selected.size());
            adapter.notifyDataSetChanged();
        };
        list.setOnItemClickListener((v,row,i,id)->{
            String pkg=shown.get(i);
            if(!selected.remove(pkg))selected.add(pkg);
            if(mode.getSelectedItemPosition()==0)mode.setSelection(1);
            update.run();
        });
        search.addTextChangedListener(new android.text.TextWatcher(){
            public void beforeTextChanged(CharSequence s,int i,int n,int k){}
            public void onTextChanged(CharSequence s,int i,int n,int k){update.run();}
            public void afterTextChanged(android.text.Editable s){}
        });
        AlertDialog dialog=new AlertDialog.Builder(a).setTitle("Приложения").setView(root)
            .setPositiveButton("Сохранить",null).setNegativeButton("Отмена",null)
            .setNeutralButton("Очистить",null).show();
        dialog.getWindow().setLayout(-1,(int)(a.getResources().getDisplayMetrics().heightPixels*0.82));
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        dialog.getButton(-3).setOnClickListener(v->{selected.clear();mode.setSelection(0);update.run();});
        dialog.getButton(-1).setOnClickListener(v->{
            int m=mode.getSelectedItemPosition();
            if(m==2 && selected.isEmpty()){a.msg("Выберите хотя бы одно приложение");return;}
            p.edit().putInt("mode",m).putStringSet("selected",selected).apply();
            dialog.dismiss();
        });
        count.setText("Загружаем приложения…");
        new Thread(()->{
            PackageManager pm=a.getPackageManager();
            Map<String,String> found=new HashMap<>();
            Intent launcher=new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
            for(ResolveInfo info:pm.queryIntentActivities(launcher,0)){
                String pkg=info.activityInfo.packageName;
                if(!pkg.equals(a.getPackageName()))found.put(pkg,info.loadLabel(pm).toString());
            }
            a.runOnUiThread(()->{
                if(!dialog.isShowing())return;
                labels.putAll(found);
                for(String pkg:selected)labels.putIfAbsent(pkg,pkg);
                update.run();
            });
        }).start();
    }
}
