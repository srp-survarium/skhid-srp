package survarium.char
{
   import SkillTreeEmblem3;
   import SkillTreeEmblem4;
   import SkillTreeEmblem5;
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.geom.ColorTransform;
   import flash.geom.Rectangle;

   // A skills tree's emblem, the one its tab in the skills window draws, for a set's skill points
   // (set-skill-points.md; the owner, 2026-12-20: "we already have skill icons in skill tree, why
   // not reuse that", "that also make it immediately obvious what it refers too"): the stock bitmap
   // itself. The tab's icon (SkillBranchTabCh's `icon`, lobby_menu.swf sprite 2033) fills its frame
   // n with tree n's: bitmap 2027 (survival, 33 x 31), 2029 (technical, 31 x 31), 2031 (anomalies,
   // 31 x 32), white glyphs the tab tints; bindings.tsv binds them to SkillTreeEmblem3 to 5.
   public final class TreeEmblem
   {
      private static const BITMAPS:Object = {
         3:SkillTreeEmblem3,
         4:SkillTreeEmblem4,
         5:SkillTreeEmblem5
      };

      // Tree `tree`'s emblem scaled into `box`, centred in it, smoothed, in `tint`.
      public static function fitted(tree:int, box:Rectangle, tint:ColorTransform) : Bitmap
      {
         var image:Bitmap = new Bitmap(new (BITMAPS[tree] as Class)() as BitmapData,"auto",true);
         var scale:Number = Math.min(box.width / image.width,box.height / image.height);
         image.scaleX = image.scaleY = scale;
         image.x = box.x + (box.width - image.width) / 2;
         image.y = box.y + (box.height - image.height) / 2;
         image.transform.colorTransform = tint;
         image.name = "tree" + tree;
         return image;
      }
   }
}
