package survarium.item
{
   import flash.utils.ByteArray;
   import survarium.constants.SuperCategory;
   import survarium.data.Guesses;
   import survarium.data.ItemData;
   import survarium.player.LocalPlayerProfile;

   // The names players give their equipment and loadouts (docs/notes/item-names.md): the owner's own,
   // shown in place of the stock name wherever the lobby shows the item or the loadout, and those of
   // the items in the kits of another player's information window.
   //
   // srp sends them as ranking rows (`91`) at places of their own: a header row, then a row a name
   // whose place says what it names. A list comes in pages (the header's `<page>;<pages>`) and is
   // taken at its last page.
   // - OWN, `N1;<kind>;<page>;<pages>`: every item name of the account's, each row's place the
   //   item's id. The kind: 0 after a sign-in (no rename sent before it is answered), 1 the answer
   //   to one rename (done or refused), 2 the names changed otherwise (a named item sold).
   // - VIEWED, `N2;<page>;<pages>`: the names of the items in the kits of the `93` that follows
   //   (it names no item ids), each row's place the kit's index in it and the slot (kit << 8 | slot).
   // - LOADOUTS, `N3;<kind>;<page>;<pages>`: the account's loadouts' names, each row's place the
   //   loadout (1 to 5); a loadout without a row is "Loadout N". The kind as OWN's.
   //
   // A rename is shown at the click (lobby-prediction.md): what is shown is srp's names with the
   // renames it has not answered laid over them, oldest first. Items and loadouts are two such
   // lists, each answered in its own order.
   public class ItemNames
   {
      public static const OWN:int = 2094000000;

      public static const VIEWED:int = OWN + 1;

      public static const LOADOUTS:int = OWN + 2;

      // the rules of a kit's name (session::v026g::item_names::given_name): trimmed, 63 bytes of
      // UTF-8 at most
      public static const NAME_BYTES:int = 63;

      // the items' names and the loadouts': {server: srp's names by key, pending: the renames srp
      // has not answered, oldest first, {key, name} (name "" the stock name), pages: the pages of
      // a list being taken}
      private static var _items:Object = nameList();

      private static var _loadouts:Object = nameList();

      // the names of the kits the next `93` shows, by kit << 8 | slot
      private static var _viewed:Object = {};

      private static var _viewedPages:Object = null;

      // told the ids whose shown name changed: InventoryList.applyNames
      public static var listener:Function = null;

      // told the loadouts (1 to 5) whose shown name changed: LocalPlayerProfile
      public static var loadoutListener:Function = null;

      private static function nameList() : Object
      {
         return {server:{},pending:[],pages:null};
      }

      // Whether an owned item takes a name of its own: a weapon or a piece of armour, no stack
      // (session::v026g::item_names::Renamable, by the same categories).
      public static function renamable(item:ItemData) : Boolean
      {
         return item != null && !item.isStack && (item.superCategory == SuperCategory.WEAPONS || item.superCategory == SuperCategory.EQUIPMENT);
      }

      // PlayerRanking.fillPlayers: rows of a names' page (true: taken).
      public static function take(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null)
         {
            return false;
         }
         var place:Number = Number(rows[0].place);
         if(place != OWN && place != VIEWED && place != LOADOUTS)
         {
            return false;
         }
         var head:Array = String(rows[0].nickname).split(";");
         if(place == OWN && head[0] == "N1")
         {
            takeOwn(_items,rows,head,listener);
         }
         else if(place == LOADOUTS && head[0] == "N3")
         {
            takeOwn(_loadouts,rows,head,loadoutListener);
         }
         else if(place == VIEWED && head[0] == "N2")
         {
            _viewedPages = page(_viewedPages,rows,int(head[1]),int(head[2]));
            if(int(head[1]) == int(head[2]) - 1)
            {
               _viewed = _viewedPages.names;
               _viewedPages = null;
            }
         }
         return true;
      }

      // A page of a list of the account's own (`<kind>;<page>;<pages>`), the list committed at its
      // last page.
      private static function takeOwn(list:Object, rows:Array, head:Array, told:Function) : void
      {
         list.pages = page(list.pages,rows,int(head[2]),int(head[3]));
         list.pages.kind = int(head[1]);
         if(int(head[2]) == int(head[3]) - 1)
         {
            var before:Object = shownAll(list);
            list.server = list.pages.names;
            if(list.pages.kind == 0)
            {
               list.pending = [];
            }
            else if(list.pages.kind == 1)
            {
               list.pending.shift();
            }
            list.pages = null;
            changedFrom(list,before,told);
         }
      }

      // The pages taken so far with one more: its first page starts the list anew.
      private static function page(pages:Object, rows:Array, at:int, count:int) : Object
      {
         if(at == 0 || pages == null)
         {
            pages = {names:{},kind:0};
         }
         for(var i:int = 1; i < rows.length; i++)
         {
            pages.names[String(rows[i].place)] = String(rows[i].nickname);
         }
         return pages;
      }

      // The name shown for a key of the list: its custom name, or null for the stock one.
      private static function shownIn(list:Object, key:int) : String
      {
         for(var i:int = list.pending.length - 1; i >= 0; i--)
         {
            if(list.pending[i].key == key)
            {
               return list.pending[i].name == "" ? null : list.pending[i].name;
            }
         }
         var name:* = list.server[String(key)];
         return name == null || name == "" ? null : String(name);
      }

      // The name shown for the account's item: its custom name, or null for the stock one.
      public static function shown(id:int) : String
      {
         return shownIn(_items,id);
      }

      // The name shown for the account's loadout (1 to 5): its custom name, or null for
      // "Loadout N".
      public static function loadoutName(loadout:int) : String
      {
         return shownIn(_loadouts,loadout);
      }

      // Every key of the list with a custom name shown.
      private static function shownAll(list:Object) : Object
      {
         var all:Object = {};
         var key:String;
         for(key in list.server)
         {
            all[key] = shownIn(list,int(key));
         }
         for each(var renamed:Object in list.pending)
         {
            all[String(renamed.key)] = shownIn(list,renamed.key);
         }
         return all;
      }

      // Tells `told` the keys whose shown name is not what it was.
      private static function changedFrom(list:Object, before:Object, told:Function) : void
      {
         var now:Object = shownAll(list);
         var keys:Array = [];
         var key:String;
         for(key in now)
         {
            if(now[key] != before[key])
            {
               keys.push(int(key));
            }
         }
         for(key in before)
         {
            if(!(key in now) && before[key] != null)
            {
               keys.push(int(key));
            }
         }
         if(keys.length > 0 && told != null)
         {
            told(keys);
         }
      }

      // A name as srp makes it of what was typed: trimmed, cut to NAME_BYTES of UTF-8 on a
      // character; "" the stock name.
      public static function given(typed:String) : String
      {
         var name:String = typed == null ? "" : typed.replace(/^\s+|\s+$/g,"");
         var bytes:ByteArray = new ByteArray();
         while(name.length > 0)
         {
            bytes.length = 0;
            bytes.writeUTFBytes(name);
            if(bytes.length <= NAME_BYTES)
            {
               break;
            }
            name = name.substr(0,name.length - 1);
         }
         return name;
      }

      // The rename laid over srp's names of the list, shown at once.
      private static function guess(list:Object, key:int, typed:String, told:Function) : Object
      {
         var renamed:Object = {key:key,name:given(typed)};
         var before:Object = shownAll(list);
         list.pending.push(renamed);
         changedFrom(list,before,told);
         return renamed;
      }

      // The player renames the account's item: shown at once, sent to srp (srp_rename_item, a
      // client patch), whose answer is taken as above. A rename whose item is a buy srp refused
      // (never sent) is taken back.
      public static function rename(id:int, typed:String) : void
      {
         var renamed:Object = guess(_items,id,typed,listener);
         LocalPlayerProfile.itemCallTold(function(step:int):void
         {
            if(step != Guesses.DROP)
            {
               return;
            }
            var at:int = _items.pending.indexOf(renamed);
            if(at != -1)
            {
               var was:Object = shownAll(_items);
               _items.pending.splice(at,1);
               changedFrom(_items,was,listener);
            }
         },"srp_rename_item",id,renamed.name);
      }

      // The player renames a loadout (1 to 5): shown at once, sent to srp (srp_rename_loadout, the
      // same client patch), whose answer (LOADOUTS, kind 1) is taken as above.
      public static function renameLoadout(loadout:int, typed:String) : void
      {
         var renamed:Object = guess(_loadouts,loadout,typed,loadoutListener);
         LocalPlayerProfile.exe("srp_rename_loadout",loadout,renamed.name);
      }

      // The `93`'s kits (fill_victory_screen_player's value: a kit or a list of them) given the
      // names srp sent before it: each named item's `srpName`. The names are used once.
      public static function stampViewed(value:*) : void
      {
         var kits:Array = value is Array ? value as Array : value != null ? [value] : [];
         for(var k:int = 0; k < kits.length; k++)
         {
            for each(var item:Object in (kits[k] == null ? null : kits[k].items))
            {
               var name:* = _viewed[String(k << 8 | int(item.slotId))];
               if(name != null)
               {
                  item.srpName = String(name);
               }
            }
         }
         _viewed = {};
      }

      // The account's own kits in its information window (LobbyMenu.showLocalPlayer): each kit's
      // items copied, each copy's `srpName` by its item id (the panel's own entries untouched).
      public static function stampOwn(kits:Array) : void
      {
         for each(var kit:Object in kits)
         {
            if(kit == null || kit.items == null)
            {
               continue;
            }
            var copies:Array = [];
            for each(var item:Object in kit.items)
            {
               var copy:Object = {};
               for(var key:String in item)
               {
                  copy[key] = item[key];
               }
               copy.srpName = shown(int(item.itemId));
               copies.push(copy);
            }
            kit.items = copies;
         }
      }

      // The harness's: srp's state forgotten, as at the movie's start.
      public static function reset() : void
      {
         _items = nameList();
         _loadouts = nameList();
         _viewed = {};
         _viewedPages = null;
      }
   }
}
