package survarium.player
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.Sprite;
   import flash.geom.ColorTransform;
   import survarium.item.ArmourSet;
   import survarium.item.ItemFactory;

   // A snapshot of one set for the current kit. The same missing slots decide which
   // icons light up, how many marks fill, and whether the bonus is active.
   public final class ArmourProgress
   {
      private var _key:String;
      private var _pieces:Array;
      private var _missing:Array;
      private var _lines:Array;
      private var _skillPoints:Object;

      public function ArmourProgress(set:ArmourSet, worn:Array)
      {
         _key = set.key;
         _pieces = set.pieces;
         _missing = set.missing(worn);
         _lines = set.lines;
         _skillPoints = set.skillPoints;
      }

      // Prefer the fewest pieces left to equip, then the most already worn.
      // Keep slot order as the tie-breaker when changing unrelated items.
      public static function nearest(worn:Array) : ArmourProgress
      {
         var best:ArmourProgress;
         var seen:Object = {};
         for each(var id:uint in worn)
         {
            for each(var key:String in ArmourSet.keys(id))
            {
               if(seen[key]) continue;
               seen[key] = true;
               var set:ArmourSet = new ArmourSet(key);
               if(!set.hasBonus) continue;
               var candidate:ArmourProgress = new ArmourProgress(set,worn);
               if(best == null || candidate._missing.length < best._missing.length ||
                  candidate._missing.length == best._missing.length && candidate.total > best.total)
                  best = candidate;
            }
         }
         return best;
      }

      public function get key() : String { return _key; }
      public function get total() : int { return _pieces.length; }
      public function get count() : int { return total - _missing.length; }
      public function get complete() : Boolean { return _missing.length == 0; }
      public function get lines() : Array { return _lines; }
      // The skill points the whole set gives, {tree, points}; null for none (ArmourSet.skillPoints).
      public function get skillPoints() : Object { return _skillPoints; }
      public function get fraction() : String { return count + " / " + total; }

      // Use whole inventory cells. Keep the last row centred for large sets on narrow cards.
      public function icons(maxWidth:int) : Sprite
      {
         var strip:Sprite = new Sprite();
         strip.name = "setPieces";
         strip.mouseEnabled = strip.mouseChildren = false;
         var columns:int = Math.max(1,Math.floor(maxWidth / 56));
         var rows:int = Math.ceil(total / columns);
         var across:int = Math.ceil(total / rows);
         var pitch:int = Math.min(76,Math.floor(maxWidth / across));
         var height:int = Math.round(pitch * 83 / 171);
         for(var i:int = 0; i < total; i++)
         {
            var id:uint = _pieces[i];
            var worn:Boolean = _missing.indexOf(id) < 0;
            var cell:Sprite = new Sprite();
            cell.name = "piece" + id;
            var row:int = int(i / across);
            var inRow:int = Math.min(across,total - row * across);
            cell.x = Math.round((across - inRow) * pitch / 2) + (i % across) * pitch;
            cell.y = row * (height + 9);
            var pixels:BitmapData = ItemFactory.inventoryIcon(id);
            if(pixels != null)
            {
               var image:Bitmap = new Bitmap(pixels,"auto",true);
               image.scaleX = image.scaleY = Math.min(pitch / pixels.width,height / pixels.height);
               image.x = Math.round((pitch - image.width) / 2);
               image.y = Math.round((height - image.height) / 2);
               // Keep dark fabric discernible on a black card even when it is missing.
               if(!worn) image.transform.colorTransform = new ColorTransform(.55,.55,.55,.65,48,48,48);
               cell.addChild(image);
            }
            cell.graphics.beginFill(worn ? 0x98BF70 : 0x626966);
            cell.graphics.drawRect(5,height + 3,pitch - 10,worn ? 2 : 1);
            cell.graphics.endFill();
            strip.addChild(cell);
         }
         return strip;
      }
   }
}
