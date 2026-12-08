package survarium.controls
{
   import flash.display.BitmapData;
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

      // Its icon: the cell the inventory draws it from (ItemFactory.createBaseItem), whole. The exe gives
      // an item its config's `ui_desc.icon` as `icon_row` and `icon_column`, from 1 (no `icon`), on its
      // kind's sheet, column by column. Its pixels are never read: the game's Scaleform gives nothing back
      // from a cell (getColorBoundsRect, copyPixels), so a cut picture was empty in every row. Null for an
      // item the game data has not, or without a cell. Shared: draw from it, never change it.
      public static function icon(dictId:int) : BitmapData
      {
         var items:ItemDescriptor = ItemDescriptor.getItemDescriptor("InventoryItems");
         if(dictId <= 0 || items == null || items.categoryOf(dictId) < 0)
         {
            return null;
         }
         var description:Object = items.getItemDescription(dictId);
         var row:int = int(description.icon_row);
         var column:int = int(description.icon_column);
         var kind:int = ItemFactory.getCategory(int(description.category));
         var sheet:IconContainer = IconContainer.getInstance(kind == SuperCategory.WEAPONS ? "weapons" : (kind == SuperCategory.EQUIPMENT ? "equipment" : "consumables"));
         if(sheet == null || row < 1 || column < 1)
         {
            return null;
         }
         return sheet.iconData((column - 1) * sheet.rows + row - 1);
      }
   }
}
