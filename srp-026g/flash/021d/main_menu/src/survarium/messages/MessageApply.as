package survarium.messages
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;

   // Leave, quit, rebind and apply settings share the 0.21 confirmation.
   public class MessageApply extends MessageAcceptBase
   {
      public var background:Sprite = new McMeesageBackground_01();
      public var textField:TextField = new TextField();
      public var btnAccept:Button = new SvButton1();
      public var btnCancel:Button = new SvButton2();

      public function MessageApply()
      {
         super();
         addChild(background);
         addChild(textField);
         addChild(btnAccept);
         addChild(btnCancel);
         btnAccept.addEventListener(ButtonEvent.CLICK,onMessageAccept);
         btnCancel.addEventListener(ButtonEvent.CLICK,onMessageCancel);
         addEventListener(Event.REMOVED_FROM_STAGE,dismissed,false,1);
         tabEnabled = true;
         textField.defaultTextFormat = new TextFormat("Calibri",18,0xbccbcb,true,null,null,null,null,TextFormatAlign.CENTER);
         textField.embedFonts = true;
         textField.filters = [new DropShadowFilter(2,90,0,1,3,3)];
         textField.wordWrap = textField.multiline = true;
         textField.mouseEnabled = textField.selectable = false;
         textField.autoSize = TextFieldAutoSize.LEFT;
      }

      // Message centres the window before it is added to the stage.
      override public function setMessageData(id:int, data:Object) : void
      {
         super.setMessageData(id,data);
         btnAccept.label = data.label_ok || LocalizationData.getName("ok").toUpperCase();
         btnCancel.label = data.label_cancel || LocalizationData.getName("cancel").toUpperCase();
         var measure:TextField = new TextField();
         measure.defaultTextFormat = btnAccept.textField.getTextFormat();
         measure.embedFonts = btnAccept.textField.embedFonts;
         measure.text = btnAccept.label;
         var buttonWidth:Number = Math.max(120,Math.ceil(measure.textWidth) + 18);
         measure.text = btnCancel.label;
         buttonWidth = Math.max(buttonWidth,Math.ceil(measure.textWidth) + 18);
         var span:Number = 2 * buttonWidth + 60;
         textField.x = textField.y = 32;
         textField.width = span - 64;
         textField.text = data.text;
         btnAccept.width = btnCancel.width = buttonWidth;
         btnAccept.x = 28;
         btnCancel.x = span - 28 - buttonWidth;
         btnAccept.y = btnCancel.y = Math.ceil(textField.textHeight) + 64;
         background.width = span;
         background.height = btnAccept.y + btnAccept.height + 23;
         var paper:Sprite = new Sprite();
         addChildAt(paper,1);
         paper.mouseEnabled = false;
         paper.graphics.beginBitmapFill(new ContextPattern());
         paper.graphics.drawRect(7,7,span - 14,background.height - 14);
         paper.graphics.endFill();
         paper.alpha = .2;
         var shade:Sprite = new Sprite();
         addChildAt(shade,2);
         shade.mouseEnabled = false;
         shade.graphics.beginFill(0,.7);
         shade.graphics.drawRect(7,7,span - 14,background.height - 14);
         shade.graphics.endFill();
      }

      // Esc dismisses the active message directly. Treat that path as a
      // cancellation before MessageBase clears the pending callback.
      private function dismissed(event:Event) : void
      {
         onMessageCancel();
      }

      override protected function onMessageCancel(event:ButtonEvent = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,dismissed);
         super.onMessageCancel();
         if(!_data) return;
         var callback:Function = _data.onNo as Function;
         _data.onNo = _data.onYes = null;
         if(callback != null) callback();
      }

      override protected function onMessageAccept(event:ButtonEvent = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,dismissed);
         super.onMessageAccept();
         if(!_data) return;
         var callback:Function = _data.onYes as Function;
         _data.onNo = _data.onYes = null;
         if(callback == null) return;
         if(callback.length == 0) callback();
         else callback(_data);
      }
   }
}
