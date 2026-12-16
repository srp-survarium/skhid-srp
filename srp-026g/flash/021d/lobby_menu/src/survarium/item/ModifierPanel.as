package survarium.item
{
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import survarium.data.LocalizationData;
   import survarium.messages.WorkshopPaper;

   public class ModifierPanel extends Sprite
   {
      public var background:WorkshopPaper;
      public var minimumWidth:Number;
      public const firstRow:Number = 44;

      public function prepare() : Boolean
      {
         var title:TextField = new TextField();
         WorkshopPaper.heading(title,250);
         title.text = LocalizationData.getName("st_srp_possible_modifiers");
         minimumWidth = Math.max(250,Math.ceil(title.textWidth) + 32);
         title.width = minimumWidth - 26;
         background = new WorkshopPaper(minimumWidth,90);
         addChild(background);
         addChild(title);
         return true;
      }

      public function top(bounds:Rectangle, row:Number) : Number
      {
         return bounds.top;
      }

      public function fit(w:Number, h:Number) : void
      {
         background.fit(w,h);
      }
   }
}
