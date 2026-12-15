package survarium.messages
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   
   public class MessageExit extends MessageAccept
   {
      
      public var textField:TextField = new TextField();
      
      public var background:Sprite = new McExitBackground();
      
      public function MessageExit()
      {
         super();
         addChild(this.background);
         var _loc1_:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var _loc2_:TextFormat = new TextFormat("Calibri",16,16777215);
         this.textField.x = 18;
         this.textField.y = 17;
         this.textField.width = 275;
         this.textField.selectable = false;
         _loc2_.align = TextFormatAlign.CENTER;
         this.textField.wordWrap = true;
         this.textField.multiline = true;
         this.textField.autoSize = TextFieldAutoSize.LEFT;
         this.textField.defaultTextFormat = _loc2_;
         this.textField.filters = _loc1_;
         addChild(this.textField);
         yesBtn.x = 11;
         yesBtn.y = this.background.height - yesBtn.height - 11;
         addChild(yesBtn);
         noBtn.x = this.background.width - noBtn.width - 11;
         noBtn.y = yesBtn.y;
         addChild(noBtn);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(Boolean(_data) && Boolean(this.textField))
         {
            this.textField.text = _data.text;
            this.textField.y = (this.background.height - yesBtn.y - this.textField.textHeight) / 2;
            addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
            if(_data)
            {
               if(_data.label_ok)
               {
                  yesBtn.label = _data.label_ok;
               }
               if(_data.label_cancel)
               {
                  noBtn.label = _data.label_cancel;
               }
            }
         }
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         if(_data)
         {
            if(_data.onNo is Function)
            {
               _data.onNo();
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"no");
         ExternalInterface.call("cancel_changes",_data.selectedIndex);
         parent.removeChild(this);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         var _loc2_:Function = null;
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("accept_changes",_data.selectedIndex);
         parent.removeChild(this);
         if(_data)
         {
            _loc2_ = _data.onYes as Function;
            _data.onNo = null;
            _data.onYes = null;
            if(_loc2_ is Function)
            {
               _loc2_(_data);
            }
         }
      }
      
      protected function onRemoved(param1:Event) : void
      {
         this.ohNo(null);
      }
   }
}

