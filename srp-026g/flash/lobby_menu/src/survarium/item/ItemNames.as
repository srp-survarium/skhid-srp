package survarium.item
{
   import flash.utils.ByteArray;
   import survarium.data.Guesses;
   import survarium.player.LocalPlayerProfile;

   // The names players give their weapons (docs/notes/item-names.md): the owner's own, shown in
   // place of the stock name wherever the lobby shows the weapon, and those of the weapons in the
   // kits of another player's information window.
   //
   // srp sends them as ranking rows (`91`) at places of their own: a header row, then a row a name
   // whose place says what it names. A list comes in pages (the header's `<page>;<pages>`) and is
   // taken at its last page.
   // - OWN, `N1;<kind>;<page>;<pages>`: every name of the account's, each row's place the item's id.
   //   The kind: 0 after a sign-in (no rename sent before it is answered), 1 the answer to one
   //   rename (done or refused), 2 the names changed otherwise (a named weapon sold).
   // - VIEWED, `N2;<page>;<pages>`: the names of the weapons in the kits of the `93` that follows
   //   (it names no item ids), each row's place the kit's index in it and the slot (kit << 8 | slot).
   //
   // A rename is shown at the click (lobby-prediction.md): what is shown is srp's names with the
   // renames it has not answered laid over them, oldest first.
   public class ItemNames
   {
      public static const OWN:int = 2094000000;

      public static const VIEWED:int = OWN + 1;

      // the rules of a kit's name (session::v026g::item_names::given_name): trimmed, 63 bytes of
      // UTF-8 at most
      public static const NAME_BYTES:int = 63;

      // srp's names, by item id
      private static var _server:Object = {};

      // the renames srp has not answered, oldest first: {id, name}; name "" the stock name
      private static var _pending:Array = [];

      // the names of the kits the next `93` shows, by kit << 8 | slot
      private static var _viewed:Object = {};

      // the pages of a list being taken: {names, kind}
      private static var _ownPages:Object = null;

      private static var _viewedPages:Object = null;

      // told the ids whose shown name changed: InventoryList.applyNames
      public static var listener:Function = null;

      // PlayerRanking.fillPlayers: rows of a names' page (true: taken).
      public static function take(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null)
         {
            return false;
         }
         var place:Number = Number(rows[0].place);
         if(place != OWN && place != VIEWED)
         {
            return false;
         }
         var head:Array = String(rows[0].nickname).split(";");
         if(place == OWN && head[0] == "N1")
         {
            _ownPages = page(_ownPages,rows,int(head[2]),int(head[3]));
            _ownPages.kind = int(head[1]);
            if(int(head[2]) == int(head[3]) - 1)
            {
               commitOwn(_ownPages.names,_ownPages.kind);
               _ownPages = null;
            }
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

      private static function commitOwn(names:Object, kind:int) : void
      {
         var before:Object = shownAll();
         _server = names;
         if(kind == 0)
         {
            _pending = [];
         }
         else if(kind == 1)
         {
            _pending.shift();
         }
         changedFrom(before);
      }

      // The name shown for the account's item: its custom name, or null for the stock one.
      public static function shown(id:int) : String
      {
         for(var i:int = _pending.length - 1; i >= 0; i--)
         {
            if(_pending[i].id == id)
            {
               return _pending[i].name == "" ? null : _pending[i].name;
            }
         }
         var name:* = _server[String(id)];
         return name == null || name == "" ? null : String(name);
      }

      // Every item with a custom name shown, by id.
      private static function shownAll() : Object
      {
         var all:Object = {};
         var id:String;
         for(id in _server)
         {
            all[id] = shown(int(id));
         }
         for each(var renamed:Object in _pending)
         {
            all[String(renamed.id)] = shown(renamed.id);
         }
         return all;
      }

      // Tells the listener the ids whose shown name is not what it was.
      private static function changedFrom(before:Object) : void
      {
         var now:Object = shownAll();
         var ids:Array = [];
         var id:String;
         for(id in now)
         {
            if(now[id] != before[id])
            {
               ids.push(int(id));
            }
         }
         for(id in before)
         {
            if(!(id in now) && before[id] != null)
            {
               ids.push(int(id));
            }
         }
         if(ids.length > 0 && listener != null)
         {
            listener(ids);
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

      // The player renames the account's weapon: shown at once, sent to srp (srp_rename_item, a
      // client patch), whose answer is taken as above. A rename whose item is a buy srp refused
      // (never sent) is taken back.
      public static function rename(id:int, typed:String) : void
      {
         var renamed:Object = {id:id,name:given(typed)};
         var before:Object = shownAll();
         _pending.push(renamed);
         changedFrom(before);
         LocalPlayerProfile.itemCallTold(function(step:int):void
         {
            if(step != Guesses.DROP)
            {
               return;
            }
            var at:int = _pending.indexOf(renamed);
            if(at != -1)
            {
               var was:Object = shownAll();
               _pending.splice(at,1);
               changedFrom(was);
            }
         },"srp_rename_item",id,renamed.name);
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
         _server = {};
         _pending = [];
         _viewed = {};
         _ownPages = null;
         _viewedPages = null;
      }
   }
}
