package survarium.messages
{
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   // Restore the small 0.21 purchase window. MessageAsk still determines
   // quantity, affordability, placement and the callbacks for the purchase.
   public class MessageBuy extends MessageAsk
   {
      private static const SPAN:int = 312;
      private const coin:HomeSilver = new HomeSilver();

      public function MessageBuy()
      {
         super();
         removeChild(background);
         background = new PortraitBackground();
         background.width = SPAN;
         addChildAt(background,0);

         btnClose = new ButtonCloseWindow2();
         btnClose.x = SPAN - 46;
         btnClose.y = 3;
         addChild(btnClose);
         _windowLabel.x = 13;
         _windowLabel.y = 8;
         _windowLabel.width = SPAN - 62;
         _windowLabel.height = 30;
         _windowLabel.embedFonts = true;
         _windowLabel.defaultTextFormat = new TextFormat("Calibri",21,0xe2ded4,true,null,null,null,null,"left");
         addChild(_windowLabel);

         content.y = 48;
         _ItemLabel.x = 12;
         _ItemLabel.y = 131;
         _ItemLabel.width = SPAN - 24;
         _ItemLabel.embedFonts = _ItemLabel.wordWrap = _ItemLabel.multiline = true;
         _ItemLabel.defaultTextFormat = new TextFormat("Calibri",18,0xe2ded4,true,null,null,null,null,"center");

         _costLabel.embedFonts = true;
         _costLabel.autoSize = TextFieldAutoSize.LEFT;
         _costLabel.defaultTextFormat = new TextFormat("Calibri",17,0xbccbcb,true);
         _CountPrice.moveIcon = false;
         _CountPrice.icon.visible = false;
         coin.width = coin.height = 21;
         coin.mouseEnabled = coin.mouseChildren = false;
         addChild(coin);
         var price:TextField = _CountPrice.textField;
         price.x = price.y = 0;
         price.embedFonts = true;
         price.autoSize = TextFieldAutoSize.LEFT;
         price.defaultTextFormat = new TextFormat("Calibri",20,0xffd18a,true);
         slider.x = (SPAN - 210) / 2;
         btnAccept.width = btnCancel.width = 136;
         btnAccept.x = 16;
         btnCancel.x = SPAN - 152;
      }

      // Message centres its renderer before adding it to the stage.
      override public function setMessageData(id:int, messageData:Object) : void
      {
         super.setMessageData(id,messageData);
         _ItemLabel.text = _data.name;
         _ItemLabel.height = Math.ceil(_ItemLabel.textHeight) + 5;
         slider.y = _ItemLabel.y + _ItemLabel.height + 5;
         _costLabel.y = slider.y + 6;
         _CountPrice.y = slider.y + 4;
         coin.y = slider.y + 8;
         btnAccept.y = btnCancel.y = slider.y + 48;
         background.height = btnAccept.y + 48;
      }

      override protected function configUI() : void
      {
         super.configUI();
         btnAccept.label = LocalizationData.getName("buy");
         _CountPrice.textField.textColor = 0xffd18a;
         // Centre the actual image, including icon-sheet offsets. Never
         // let a tall preview occupy the title strip or the item name.
         var box:Rectangle = content.getBounds(content);
         if(box.width && box.height)
         {
            var zoom:Number = Math.min(1,(SPAN - 32) / box.width,78 / box.height);
            content.scaleX = content.scaleY = zoom;
            content.x = Math.round(SPAN / 2 - (box.x + box.width / 2) * zoom);
            content.y = Math.round(88 - (box.y + box.height / 2) * zoom);
         }
         updateCostPos();
      }

      override protected function updateCostPos() : void
      {
         if(slider.visible)
         {
            coin.x = slider.x + 115;
         }
         else
         {
            _costLabel.x = Math.round((SPAN - _costLabel.width - 34 - _CountPrice.textField.width) / 2);
            coin.x = _costLabel.x + _costLabel.width + 8;
         }
         _CountPrice.x = coin.x + 26;
      }
   }
}
