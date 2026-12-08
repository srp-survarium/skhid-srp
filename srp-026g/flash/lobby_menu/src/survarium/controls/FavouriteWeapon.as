package survarium.controls
{
   import flash.display.BitmapData;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.utils.Dictionary;
   import survarium.constants.SuperCategory;
   import survarium.data.IconContainer;
   import survarium.data.ItemDescriptor;
   import survarium.item.ItemFactory;

   // A player's favourite weapon on the Players page (the stock ranking window; docs/notes/lobby.md
   // §2.16): the weapon it played the most matches with in the last 30 days, and that number. srp sends
   // it in the ranking's rows (`91`) and the player's own (`90`): `ranking` the matches, 0 for none, and
   // the weapon's items_dict id `ranking - ranking_diff` (the exe gives `90`'s two numbers as the first
   // and their difference, `91`'s as they are; srp writes both so).
   public final class FavouriteWeapon
   {
      // The icons cut to their pictures, by items_dict id (icon).
      private static var _icons:Dictionary = new Dictionary();

      // The matches played with it; 0: no favourite.
      public static function games(row:Object) : int
      {
         return row != null ? Math.max(0,int(row.ranking)) : 0;
      }

      // Its items_dict id; 0 without one.
      public static function weapon(row:Object) : int
      {
         var n:int = games(row);
         return n > 0 ? n - int(row.ranking_diff) : 0;
      }

      // Its icon in the lobby's sheets, as the inventory draws it (ItemFactory.createBaseItem: the
      // item's `icon` on its kind's sheet), cut to its picture: a cell has room around the gun, which
      // would make it small in a row's height. Null for an item the game data has not. Shared: draw
      // from it, never change it.
      public static function icon(dictId:int) : BitmapData
      {
         var picture:BitmapData = _icons[dictId];
         if(picture == null)
         {
            // None is kept: the items' dictionary may come after an ask.
            picture = cut(cell(dictId));
            if(picture != null)
            {
               _icons[dictId] = picture;
            }
         }
         return picture;
      }

      private static function cell(dictId:int) : BitmapData
      {
         var items:ItemDescriptor = ItemDescriptor.getItemDescriptor("InventoryItems");
         if(dictId <= 0 || items == null || items.categoryOf(dictId) < 0)
         {
            return null;
         }
         var description:Object = items.getItemDescription(dictId);
         var kind:int = ItemFactory.getCategory(int(description.category));
         var sheet:IconContainer = IconContainer.getInstance(kind == SuperCategory.WEAPONS ? "weapons" : (kind == SuperCategory.EQUIPMENT ? "equipment" : "consumables"));
         return sheet != null ? sheet.iconData(uint(description.icon)) : null;
      }

      private static function cut(cell:BitmapData) : BitmapData
      {
         if(cell == null)
         {
            return null;
         }
         var shown:Rectangle = cell.getColorBoundsRect(0xFF000000,0,false);
         if(shown.width < 1 || shown.height < 1)
         {
            return null;
         }
         var picture:BitmapData = new BitmapData(shown.width,shown.height,true,0);
         picture.copyPixels(cell,shown,new Point(0,0));
         return picture;
      }
   }
}
