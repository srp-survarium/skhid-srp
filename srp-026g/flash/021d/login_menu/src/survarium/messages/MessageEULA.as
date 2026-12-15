package survarium.messages
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.controls.Label;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.controls.TextArea;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import survarium.controls.Message;
   
   public class MessageEULA extends MessageAccept
   {
      
      public var textField:TextArea = new EulaTextArea();
      
      public var labelField:Label = new BigLabel();
      
      public var background:Sprite = new BackgroundEULA();
      
      public var scrollBar:ScrollBar = new SrvScrollBar();
      
      public function MessageEULA()
      {
         super();
         this.textField.name = "CCA";
         this.textField.text = "";
         this.textField.scrollBar = this.scrollBar;
         this.background.width = 500;
         this.background.height = 550;
         addChild(this.background);
         addChild(this.scrollBar);
         addChild(this.textField);
         addChild(this.labelField);
         this.scrollBar.x = this.background.width - 15;
         this.scrollBar.height = this.background.height - 100;
         this.labelField.x = 50;
         this.labelField.y = 10;
         this.textField.editable = false;
         var filters:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var frLabel:TextFormat = new TextFormat("Calibri",16,16777215);
         this.textField.x = 18;
         this.textField.y = 55;
         this.scrollBar.y = 55;
         this.textField.setSize(this.background.width - 45,this.background.height - 100);
         frLabel.align = TextFormatAlign.CENTER;
         yesBtn.enabled = false;
         yesBtn.y = this.background.height - yesBtn.height - 7;
         addChild(yesBtn);
         noBtn.x = this.background.width - noBtn.width - 11;
         noBtn.y = yesBtn.y;
         addChild(noBtn);
         yesBtn.x = noBtn.x - noBtn.width - 11;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(Boolean(_data) && Boolean(this.textField))
         {
            this.textField.addEventListener(ComponentEvent.STATE_CHANGE,this.checkAcceptBtnState);
            this.textField.text = _data.text;
            this.labelField.text = _data.label_window;
            addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
            this.textField.addEventListener(Event.SCROLL,this.checkAcceptBtn);
            this.textField.textField.appendText("");
            this.textField.position = 0;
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
      
      override protected function draw() : void
      {
         super.draw();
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
         if(!yesBtn.enabled)
         {
            return;
         }
         if(Boolean(_data))
         {
            if(_data.onYes is Function)
            {
               _data.onYes();
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"yes",_data);
         parent.removeChild(this);
      }
      
      protected function checkAcceptBtnState(e:Event = null) : void
      {
         this.textField.removeEventListener(ComponentEvent.STATE_CHANGE,this.checkAcceptBtnState);
         this.checkAcceptBtn();
      }
      
      protected function checkAcceptBtn(e:Event = null) : void
      {
         if(this.textField.position == this.textField.textField.maxScrollV)
         {
            this.textField.removeEventListener(Event.SCROLL,this.checkAcceptBtn);
            yesBtn.enabled = true;
         }
      }
      
      protected function onRemoved(e:Event) : void
      {
         this.ohNo(null);
      }
   }
}

