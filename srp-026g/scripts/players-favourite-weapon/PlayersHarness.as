package {
 import flash.display.*;
 import flash.events.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 // The Players page (the stock ranking window, PlayerRanking): each player's favourite weapon, its lobby
 // icon and the games played with it in the last 30 days, in the column the rating had. srp sends the
 // ranking's rows (`91`) and the player's own (`90`, ranking_set_player) with `ranking` the games (0: no
 // favourite) and the weapon's items_dict id `ranking - ranking_diff` (lobby.md §2.16), the list in its
 // order: most games first, players with none last. The harness makes the movie's own page
 // (SrvPlayerRanking), gives it a count, the own row and the rows as the exe does, and checks:
 // - each row with games shows its weapon's icon and the number: the very cell the inventory draws the item
 //   from (the lobby's weapon sheet, the movie's own, at the item's `icon_row` and `icon_column` as the exe
 //   gives them; a gun is drawn there), never pixels read from it (the game's Scaleform reads none back); a row without shows neither; no arrow or (+n) of the rating;
 // - the rows come in the server's order, the games never growing down the list;
 // - the own row (under the list) the same;
 // - the page's title and the column's heading in every dictionary, inside their fields.
 // Traces PLAYERS lines, `PLAYERS shot <name>` when a capture is due, `PLAYERS RESULT pass|fail: ...`.
 public class PlayersHarness extends Sprite {
  private static const LANGUAGES:Array=["english","ukrainian","russian","german","polish","serbian","czech","hungarian","finnish","belarusian","croatian","portuguese"];
  // Real items of the game data (the stock resources.db's items_dict and each one's config): items_dict id ->
  // [item_category, ui_desc.icon row, column]: the AK-74M, AK-12, A-545 (assault rifles, 8), SV-98 (a sniper
  // rifle, 13) and PM (a pistol, 17).
  private static const WEAPONS:Object={3:[8,10,2],363:[8,3,3],220:[8,16,2],149:[13,14,2],89:[17,17,1]};
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var dictionaries:Object={};
  private var failures:Array=[];
  private var stage_:String="";
  private var step:int=0, wait:int=0;
  private var host:Sprite=new Sprite();
  private var page:Object, Loc:Object;
  private var rows:Array=[];
  private var own:Object;
  private var before:Boolean;
  public function PlayersHarness() {
   stage.align=StageAlign.TOP_LEFT;stage.scaleMode=StageScaleMode.NO_SCALE;
   graphics.beginFill(0x1B201E);graphics.drawRect(0,0,stage.stageWidth,stage.stageHeight);graphics.endFill();
   loadDictionary(0);
  }
  private function loadDictionary(i:int):void {
   if(i==LANGUAGES.length) {
    loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
    loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();failures.push("uncaught "+e.error);});
    loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
    return;
   }
   var tsv:URLLoader=new URLLoader();
   tsv.addEventListener(Event.COMPLETE,function(e:Event):void {
    // The texts the exe gives the lobby: a stock key without its `st_`, srp's under its own name.
    var t:Object={};
    for each(var line:String in String(tsv.data).split("\n")) {
     var f:Array=line.split("\t");
     if(f.length!=2 || String(f[0]).indexOf("st_")!=0) continue;
     t[String(f[0]).substr(3)]=f[1];
     if(String(f[0]).indexOf("st_srp_")==0) t[f[0]]=f[1];
    }
    dictionaries[LANGUAGES[i]]=t;
    loadDictionary(i+1);
   });
   tsv.load(new URLRequest(LANGUAGES[i]+".tsv"));
  }
  private function C(name:String):Class {return domain.getDefinition(name) as Class;}
  private function check(ok:Boolean,why:String):void {if(!ok) failures.push(stage_+": "+why);}
  private function say(text:String):void {trace("PLAYERS "+text);}
  // A row as the exe gives it: the games in `ranking`, the weapon `ranking - ranking_diff`.
  private function row(place:int,name:String,games:int,weapon:int):Object {
   return {place:place,nickname:name,ranking:games,ranking_diff:games-weapon};
  }
  private function loaded(e:Event):void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    addChild(loader);
    addChild(host);
    var Scene:Object=domain.getDefinition("MainScene");Scene.stage=host;Scene.scaleFactor=1;
    Loc=domain.getDefinition("survarium.data.LocalizationData");
    C("scaleform.clik.controls.ToolTip")["tipContainer"]=new Sprite();
    // The lobby's weapon sheet (LobbyMenu.parseSpriteSheets) and the items' dictionary the exe gives it.
    var Container:Class=C("survarium.data.IconContainer");
    new Container("weapons",171,83,new (C("LobbyMenu_WeaponIcons"))(),true,0,0,8,false);
    var Descriptor:Class=C("survarium.data.ItemDescriptor");
    var items:Array=[];
    // As the exe makes an entry (0x286680): the config's ui_desc.icon as icon_row and icon_column, no `icon`.
    for(var id:String in WEAPONS) items.push({dictId:int(id),category:WEAPONS[id][0],icon_row:WEAPONS[id][1],icon_column:WEAPONS[id][2],name:"Weapon "+id,is_stack:false});
    new Descriptor("InventoryItems").setItemsDictionary(items);
    var games:Array=[41,40,40,33,27,19,12,12,9,7,5,4,3,2,2,1,1,0,0,0,0,0];
    var weapons:Array=[3,363,3,220,149,89,363,220,149,3,89,363,220,3,149,89,363,0,0,0,0,0];
    // The movie of before this page (no FavouriteWeapon) is given ratings as srp sent them, for its picture.
    before=!domain.hasDefinition("survarium.controls.FavouriteWeapon");
    for(var i:int=0;i<games.length;i++) rows.push(before ? {place:i+1,nickname:"Player"+(i+1),ranking:1400-i*13,ranking_diff:i%3==0 ? -4 : 4} : row(i+1,"Player"+(i+1),games[i],weapons[i]));
    rows[6].nickname="Sheep";
    own=before ? {place:7,nickname:"Sheep",ranking:rows[6].ranking,ranking_diff:4} : row(7,"Sheep",12,363);
    page=new (C("SrvPlayerRanking"))();
    // The texts after the page, as the exe gives them (the page keeps its callback for every language).
    Loc.setData(dictionaries.english);
    host.addChild(page as DisplayObject);
    page.x=int((stage.stageWidth-page.width)/2);page.y=int((stage.stageHeight-page.height)/2);
    // As the exe: the count (`8F`/`9D`), the own row (`90`), the page opened, then the rows (`91`).
    page.totalPlayers=rows.length;
    page.player_data=own;
    page.visible=true;
    page.onActivate();
    page.fillPlayers(rows.concat());
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error) {finish("setup: "+err+" "+err.getStackTrace());}
  }
  private function tick(e:Event):void {
   if(wait>0){wait--;return;}
   try {
    switch(step++) {
     case 0: wait=30;break;
     case 1: say("shot page");wait=90;if(before) step=99;break;
     case 2: column();break;
     case 3: if(languages()) step--;wait=2;break;
     default: finish(before ? "before: the movie of before, its picture only" : failures.length ? "fail: "+failures.join("; ") : "pass");
    }
   } catch(err:Error) {finish("at "+stage_+": "+err+" "+err.getStackTrace());}
  }
  // The renderers the list shows, top first.
  private function renderers():Array {
   var list:Object=page.list, out:Array=[];
   for(var i:int=0;i<list.rowCount;i++) {
    var r:Object=list.getRendererAt(i);
    if(r==null) continue;
    if(r.hasOwnProperty("txNickname") && r.visible && r.data) out.push(r);
   }
   out.sortOn("y",Array.NUMERIC);
   return out;
  }
  private function shows(r:Object,why:String):void {
   var d:Object=r.data;
   var games:int=int(d.ranking), weapon:int=games-int(d.ranking_diff);
   var icon:Bitmap=r.hasOwnProperty("weaponIcon") ? r.weaponIcon as Bitmap : null;
   check(icon!=null,why+": no icon field");
   if(icon==null) return;
   if(games>0) {
    check(icon.visible && icon.bitmapData!=null,why+" "+d.nickname+": the weapon's icon");
    check(r.txRanking.text==String(games),why+" "+d.nickname+": the games, "+r.txRanking.text);
    check(icon.x+icon.width<=r.txRanking.x+r.txRanking.getLineMetrics(0).x,why+" "+d.nickname+": the icon left of the number");
    check(icon.height<=r.height,why+" "+d.nickname+": the icon inside its row");
    check(r.weaponDictId==weapon,why+" "+d.nickname+": weapon "+r.weaponDictId+", want "+weapon);
    var sheet:Object=C("survarium.data.IconContainer").getInstance("weapons"), cell:Array=WEAPONS[weapon];
    var want:BitmapData=cell!=null ? sheet.iconData((cell[2]-1)*sheet.rows+cell[1]-1) : null;
    check(want!=null && icon.bitmapData==want,why+" "+d.nickname+": the inventory's own cell of weapon "+weapon);
    check(want!=null && want.getColorBoundsRect(0xFF000000,0,false).width>40,why+" "+d.nickname+": a gun drawn in weapon "+weapon+"'s cell");
   } else {
    check(!icon.visible,why+" "+d.nickname+": no icon without games");
    check(r.txRanking.text=="",why+" "+d.nickname+": no number without games");
   }
   check(!r.txRankingMoved.visible && !r.moveSing.visible,why+" "+d.nickname+": no change of a rating, no arrow");
  }
  private function column():void {
   stage_="rows";
   var shown:Array=renderers();
   check(shown.length>=15,"rows shown: "+shown.length);
   var last:int=int.MAX_VALUE, withGames:int=0, without:int=0;
   for each(var r:Object in shown) {
    var games:int=int(r.data.ranking);
    check(games<=last,"by the games, most first: "+games+" after "+last);
    last=games;
    if(games>0) withGames++; else without++;
    shows(r,"a row");
   }
   check(withGames>0 && without>0,"rows with and without a favourite shown: "+withGames+" "+without);
   stage_="own row";
   check(page.playerPlace.data==own,"the own row has the player's data");
   shows(page.playerPlace,"the own row");
   say("rows "+shown.length+" with "+withGames+" without "+without);
  }
  private var language:int=0;
  // One language a call; true while languages are left.
  private function languages():Boolean {
   var name:String=LANGUAGES[language++];
   stage_=name;
   Loc.setData(dictionaries[name]);
   var heading:TextField=page.txRanking, title:TextField=page.txLabel;
   var want:String=dictionaries[name].st_srp_players_favourite_weapon;
   check(want!=null && want.length>0,"the heading's text");
   check(heading.text==want,"the heading: "+heading.text);
   check(heading.textWidth<=heading.width-4,"the heading fits: "+heading.textWidth+" of "+heading.width);
   check(title.text==dictionaries[name].st_srp_players_title,"the title: "+title.text);
   check(title.textWidth<=title.width-4,"the title fits");
   // The boxes over the list: the place, the count of players, the own favourite.
   var count:TextField=page.txPlayers, box:TextField=page.txRanking2, third:TextField=page.txClan2;
   check(box.text==title.text,"the second box's label: "+box.text);
   check(count.text==String(rows.length),"the count of players: "+count.text);
   check(box.x+2+box.textWidth+8<=count.x+count.width-2-count.textWidth,"the count right of its label");
   check(third.text==want,"the third box's label: "+third.text);
   var mine:Object=page.playerPlace, icon:Bitmap=mine.weaponIcon;
   check(third.x+2+third.textWidth+8<=page.playerPlace.x+icon.x,"the own favourite right of its label: "+(third.x+2+third.textWidth)+" "+(page.playerPlace.x+icon.x));
   check(icon.width>=30,"the own icon not squeezed: "+icon.width);
   var end:Number=page.playerPlace.x+mine.txRanking.x+mine.txRanking.getLineMetrics(0).x+mine.txRanking.textWidth;
   check(end<=page.list.x+page.list.width-12,"the own number inside the third box: "+end);
   check(third.textColor==box.textColor && (uint(third.defaultTextFormat.color) & 0xFFFFFF)==(uint(box.defaultTextFormat.color) & 0xFFFFFF),"the third box's label as the second's, not greyed, in its format too");
   check(!page.btnClanRank.visible,"no clan ranking button");
   say(name+": "+title.text+" / "+heading.text);
   if(language==LANGUAGES.length) {Loc.setData(dictionaries.english);return false;}
   return true;
  }
  private function finish(result:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("PLAYERS RESULT "+result);
   fscommand("quit");
  }
 }
}
