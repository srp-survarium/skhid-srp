package survarium.item
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import survarium.controls.ItemInfoRenderer;
   import survarium.data.LocalizationData;

   // The stock modifier panel borrows the card's frame and separator.
   // Their nested fields become available on the first visible frame.
   public class ModifierPanel extends Sprite
   {
      private static const GAP:Number = 3;
      private var skin:ItemInfoRenderer = ItemInfoRenderer.warningSkin();
      private var body:MovieClip;
      private var heading:MovieClip;
      public var background:MovieClip;
      public var minimumWidth:Number;
      public var firstRow:Number;

      public function ModifierPanel()
      {
         super();
         addChild(skin);
      }

      public function prepare() : Boolean
      {
         if(!skin.background || !skin.topBlackContainer || !skin.criticalSeparator || !skin.criticalSeparator.textField)
            return false;
         background = skin.background;
         body = skin.topBlackContainer;
         heading = skin.criticalSeparator;
         addChild(background);
         addChild(body);
         addChild(heading);
         removeChild(skin);
         skin = null;
         heading.visible = true;
         heading.textField.text = LocalizationData.getName("st_srp_possible_modifiers");
         heading.y = 2 + GAP - heading.textField.y;
         minimumWidth = heading.width + 12;
         firstRow = 2 + GAP + heading.textField.textHeight + 4 + GAP;
         return true;
      }

      public function top(bounds:Rectangle, row:Number) : Number
      {
         return Math.max(bounds.top,Math.min(row,bounds.bottom - background.height));
      }

      public function fit(w:Number, h:Number) : void
      {
         background.x = background.y = 0;
         background.width = w;
         background.height = h;
         body.x = body.y = 2;
         body.width = w - 4;
         body.height = h - 4;
         heading.x = (w - heading.width) / 2;
      }
   }
}
