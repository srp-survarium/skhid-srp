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
   
   public class MessageApply extends MessageAccept
   {
      
      public var textField:TextField = new TextField();
      
      public var background:Sprite = new MessagePaperBackground();
      
      public function MessageApply()
      {
         super();
         this.background.width = 307;
         this.background.height = 128;
         addChild(this.background);
         var filters:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var frLabel:TextFormat = new TextFormat("Calibri",16,16777215);
         this.textField.x = 18;
         this.textField.y = 17;
         this.textField.width = 275;
         this.textField.selectable = false;
         frLabel.align = TextFormatAlign.CENTER;
         this.textField.wordWrap = true;
         this.textField.multiline = true;
         this.textField.autoSize = TextFieldAutoSize.LEFT;
         this.textField.defaultTextFormat = frLabel;
         this.textField.filters = filters;
         addChild(this.textField);
         yesBtn.x = 11;
         yesBtn.y = 83;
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
            addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
            if(Boolean(_data))
            {
               if(Boolean(_data.label_ok))
               {
                  yesBtn.label = _data.label_ok;
               }
               if(Boolean(_data.label_cancel))
               {
                  noBtn.label = _data.label_cancel;
               }
            }
         }
      }
      
      override protected function ohNo(event:ButtonEvent) : void
      {
         if(Boolean(_data))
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
      
      override protected function ohYes(event:ButtonEvent) : void
      {
         var fn:Function = null;
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("accept_changes",_data.selectedIndex);
         parent.removeChild(this);
         if(Boolean(_data))
         {
            fn = _data.onYes as Function;
            _data.onNo = null;
            _data.onYes = null;
            if(fn is Function)
            {
               fn(_data);
            }
         }
      }
      
      protected function onRemoved(e:Event) : void
      {
         this.ohNo(null);
      }
   }
}

