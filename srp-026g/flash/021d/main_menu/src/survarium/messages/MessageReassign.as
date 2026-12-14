package survarium.messages
{
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   
   public class MessageReassign extends MessageAccept
   {
      
      public var textField:TextField = new TextField();
      
      public var background:Sprite = new MessageThinBackground();
      
      public function MessageReassign()
      {
         super();
         this.background.width = 307;
         this.background.height = 128;
         addChild(this.background);
         var _loc1_:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var _loc2_:TextFormat = new TextFormat("Verdana",16,16777215);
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
         yesBtn.y = 83;
         addChild(yesBtn);
         noBtn.x = this.background.width - noBtn.width - yesBtn.x;
         noBtn.y = yesBtn.y;
         addChild(noBtn);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(Boolean(_data) && Boolean(this.textField))
         {
            trace("messageReassing::",_data.label_ok,_data.label_cancel);
            if(_data.label_ok)
            {
               yesBtn.label = _data.label_ok;
            }
            if(_data.label_cancel)
            {
               noBtn.label = _data.label_cancel;
            }
            this.textField.autoSize = TextFieldAutoSize.LEFT;
            this.textField.text = _data.text;
            this.background.height = this.textField.textHeight + 95;
            yesBtn.y = this.background.height - 43;
            noBtn.y = this.background.height - 43;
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
         Message.onClick(_id,"no");
         ExternalInterface.call("reassign_cancel_clicked");
         parent.removeChild(this);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         if(_data)
         {
            if(_data.onYes is Function)
            {
               _data.onYes();
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("reassign_ok_clicked");
         parent.removeChild(this);
      }
   }
}

