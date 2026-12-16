package
{
   import flash.display.MovieClip;
   import flash.geom.Rectangle;

   // The inventory's own Equipment mark, with the same two lit states.
   public dynamic class SetEmblem extends MovieClip
   {
      public function SetEmblem()
      {
         mouseChildren = false;
         name = "setEmblem";
      }

      public function display(lit:Boolean, size:int) : void
      {
         var emblem:MovieClip = getChildAt(0) as MovieClip;
         emblem.gotoAndStop(lit ? 8 : 2);
         var bounds:Rectangle = emblem.getBounds(emblem);
         emblem.scaleX = emblem.scaleY = (size - 3) / Math.max(bounds.width,bounds.height);
         emblem.x = Math.round(size / 2 - (bounds.x + bounds.width / 2) * emblem.scaleX);
         emblem.y = Math.round(size / 2 - (bounds.y + bounds.height / 2) * emblem.scaleY);
         graphics.clear();
         graphics.beginFill(0,.01);
         graphics.drawRect(0,0,size,size);
         graphics.endFill();
      }
   }
}
