package survarium.messages
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.SilverPrice;
   import survarium.data.LocalizationData;

   public class MessageApply extends MessageAccept
   {
      private static const WIDTH:int = 300;
      private static const BOTTOM:int = 23;
      private static const GAP:int = 4;
      public var textField:TextField = MessagePaper.caption(WIDTH);
      public var background:Sprite = new MessagePaper();

      public function MessageApply()
      {
         super();
         addChild(background);
         addChild(textField);
         addChild(btnAccept);
         addChild(btnCancel);
      }

      // The queue centres the dialog before it goes on stage. Measure all
      // rows here, including a multi-line translation or the proceeds of a sale.
      override public function setMessageData(id:int, value:Object) : void
      {
         super.setMessageData(id,value);
         // System messages arrive as text. MessageApplyExternal wraps it at configUI.
         var data:Object = value is String ? {text:value} : value;
         if(!data) return;
         textField.text = data.text;
         // The character form supplies its own controls and dimensions.
         if(!(this is MessageCreateChar)) layout(data);
      }

      private function layout(data:Object) : void
      {
         var measure:TextField = new TextField();
         measure.defaultTextFormat = btnAccept.textField.getTextFormat();
         measure.embedFonts = btnAccept.textField.embedFonts;
         measure.text = data.label_ok ? data.label_ok : LocalizationData.getName("ok");
         var buttonWidth:Number = Math.max(data.silver != undefined ? 136 : 120,Math.ceil(measure.textWidth) + 18);
         measure.text = data.label_cancel ? data.label_cancel : LocalizationData.getName("cancel");
         buttonWidth = Math.max(buttonWidth,Math.ceil(measure.textWidth) + 18);
         btnAccept.width = btnCancel.width = buttonWidth;
         if(data.silver != undefined)
         {
            sale(uint(data.silver),buttonWidth);
            return;
         }
         var width:Number = Math.max(WIDTH,2 * buttonWidth + GAP + BOTTOM * 2);
         var top:Number = textField.y + textField.textHeight;
         textField.x = Math.round((width - textField.width) / 2);
         btnAccept.y = btnCancel.y = Math.round(top + 32);
         btnAccept.x = width / 2 - GAP / 2 - btnAccept.width;
         btnCancel.x = width / 2 + GAP / 2;
         MessagePaper(background).fit(width,btnAccept.y + btnAccept.height + BOTTOM);
      }

      // The duplicate-sale confirmation is the only apply message with
      // proceeds. Measure the translated title and buttons before centring.
      private function sale(proceeds:uint, buttonWidth:Number) : void
      {
         var title:TextField = new TextField();
         WorkshopPaper.heading(title,250);
         title.text = LocalizationData.getName("st_srp_inventory_sell_duplicates");
         var span:Number = Math.max(2 * buttonWidth + 40,Math.ceil(title.textWidth) + 66);
         title.width = span - 62;
         addChild(title);
         btnClose = new ButtonCloseWindow2();
         btnClose.x = span - 46;
         btnClose.y = 3;
         addChild(btnClose);
         textField.width = span - 32;
         textField.x = 16;
         textField.y = 54;
         var price:SilverPrice = new SilverPrice(null,span / 2);
         price.cost = proceeds;
         price.y = textField.y + Math.ceil(textField.textHeight) + SilverPrice.GAP;
         addChild(price);
         btnAccept.x = span / 2 - 4 - buttonWidth;
         btnCancel.x = span / 2 + 4;
         btnAccept.y = btnCancel.y = price.windowHeight - SilverPrice.BUTTON_AREA;
         removeChild(background);
         background = new WorkshopPaper(span,price.windowHeight);
         addChildAt(background,0);
      }

      override protected function configUI() : void
      {
         super.configUI();
         if(!_data) return;
         if(background is WorkshopPaper) WorkshopPaper.center(this,WorkshopPaper(background));
         if(_data.label_ok) btnAccept.label = _data.label_ok;
         if(_data.label_cancel) btnCancel.label = _data.label_cancel;
         addEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
      }

      override protected function cleanUp(e:Event = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,onRemoved);
         super.cleanUp(e);
      }

      override protected function onMessageCancel(event:ButtonEvent = null) : void
      {
         super.onMessageCancel();
         if(!_data) return;
         var callback:Function = _data.onNo as Function;
         _data.onNo = _data.onYes = null;
         if(callback != null) callback();
      }

      override protected function onMessageAccept(event:ButtonEvent = null) : void
      {
         super.onMessageAccept();
         if(!_data) return;
         var callback:Function = _data.onYes as Function;
         _data.onNo = _data.onYes = null;
         // Exit and swaps take no arguments. A pending purchase takes its data back.
         if(callback == null) return;
         if(callback.length == 0) callback();
         else callback(_data);
      }

      protected function onRemoved(e:Event) : void
      {
         onMessageCancel();
      }
   }
}
