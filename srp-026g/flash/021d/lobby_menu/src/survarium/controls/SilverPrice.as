package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.Util;
   import survarium.buttons.CheckBoxValue;

   // Use the purchase window's coin and type for both prices and proceeds.
   // The workshop keeps a hidden timeline anchor as its rows move. A sale
   // places the price directly, with no timeline control.
   public class SilverPrice extends Sprite
   {
      public static const GAP:Number = 14;
      public static const BUTTON_AREA:Number = 47;

      private const coin:HomeSilver = new HomeSilver();
      private const amount:TextField = new TextField();
      private var anchor:CheckBoxValue;

      public function SilverPrice(stood:CheckBoxValue, centreX:Number)
      {
         super();
         mouseChildren = mouseEnabled = false;
         x = centreX;
         coin.width = coin.height = 21;
         coin.y = 4;
         addChild(coin);
         amount.embedFonts = true;
         amount.autoSize = TextFieldAutoSize.LEFT;
         amount.defaultTextFormat = new TextFormat("Calibri",20,0xffd18a,true);
         addChild(amount);
         anchor = stood;
         if(anchor)
         {
            anchor.visible = false;
            anchor.parent.addChildAt(this,anchor.parent.getChildIndex(anchor));
         }
         cost = 0;
      }

      public function set cost(value:uint) : void
      {
         amount.text = Util.getMoneyString(value).slice(0,-1);
         coin.x = -Math.round((26 + amount.width) / 2);
         amount.x = coin.x + 26;
         if(anchor) y = anchor.y + (anchor.textFieldValue ? anchor.textFieldValue.y : 0);
      }

      public function get windowHeight() : Number
      {
         return y + amount.height + GAP + BUTTON_AREA;
      }

      public function fitWindow(background:DisplayObject, buttons:Array) : void
      {
         var underButtons:Number = background.height - DisplayObject(buttons[0]).y;
         var top:Number = windowHeight - BUTTON_AREA;
         for each(var button:DisplayObject in buttons) button.y = top;
         background.height = top + underButtons;
      }
   }
}
