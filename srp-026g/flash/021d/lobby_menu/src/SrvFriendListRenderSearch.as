package
{
   import adobe.utils.*;
   import flash.accessibility.*;
   import flash.desktop.*;
   import flash.display.*;
   import flash.errors.*;
   import flash.events.*;
   import flash.external.*;
   import flash.filters.*;
   import flash.geom.*;
   import flash.globalization.*;
   import flash.media.*;
   import flash.net.*;
   import flash.net.drm.*;
   import flash.printing.*;
   import flash.profiler.*;
   import flash.sampler.*;
   import flash.sensors.*;
   import flash.system.*;
   import flash.text.*;
   import flash.text.engine.*;
   import flash.text.ime.*;
   import flash.ui.*;
   import flash.utils.*;
   import flash.xml.*;
   import survarium.friends.FriendListRenderS;
   
   public dynamic class SrvFriendListRenderSearch extends FriendListRenderS
   {
      
      public var __setPropDict:Dictionary = new Dictionary(true);
      
      public var __lastFrameProp:int = -1;
      
      public function SrvFriendListRenderSearch()
      {
         super();
         addFrameScript(0,this.frame1,9,this.frame10,10,this.frame11,19,this.frame20,20,this.frame21,29,this.frame30,39,this.frame40,49,this.frame50,59,this.frame60,69,this.frame70,70,this.frame71,79,this.frame80);
         addEventListener(Event.FRAME_CONSTRUCTED,this.__setProp_handler,false,0,true);
      }
      
      internal function __setProp_name_tx_SrvFriendListRenderSearch_Layer2_0(param1:int) : *
      {
         if(name_tx != null && param1 >= 1 && param1 <= 70 && (this.__setPropDict[name_tx] == undefined || !(int(this.__setPropDict[name_tx]) >= 1 && int(this.__setPropDict[name_tx]) <= 70)))
         {
            this.__setPropDict[name_tx] = param1;
            try
            {
               name_tx["componentInspectorSetting"] = true;
            }
            catch(e:Error)
            {
            }
            name_tx.enabled = true;
            name_tx.enableInitCallback = false;
            name_tx.visible = true;
            try
            {
               name_tx["componentInspectorSetting"] = false;
            }
            catch(e:Error)
            {
            }
         }
      }
      
      internal function __setProp_name_tx_SrvFriendListRenderSearch_Layer2_70(param1:int) : *
      {
         if(name_tx != null && param1 >= 71 && param1 <= 80 && (this.__setPropDict[name_tx] == undefined || !(int(this.__setPropDict[name_tx]) >= 71 && int(this.__setPropDict[name_tx]) <= 80)))
         {
            this.__setPropDict[name_tx] = param1;
            try
            {
               name_tx["componentInspectorSetting"] = true;
            }
            catch(e:Error)
            {
            }
            name_tx.enabled = true;
            name_tx.enableInitCallback = false;
            name_tx.visible = false;
            try
            {
               name_tx["componentInspectorSetting"] = false;
            }
            catch(e:Error)
            {
            }
         }
      }
      
      internal function __setProp_handler(param1:Object) : *
      {
         var _loc2_:int = currentFrame;
         if(this.__lastFrameProp == _loc2_)
         {
            return;
         }
         this.__lastFrameProp = _loc2_;
         this.__setProp_name_tx_SrvFriendListRenderSearch_Layer2_0(_loc2_);
         this.__setProp_name_tx_SrvFriendListRenderSearch_Layer2_70(_loc2_);
      }
      
      internal function frame1() : *
      {
         name_tx.textColor = 16777215;
      }
      
      internal function frame10() : *
      {
         stop();
      }
      
      internal function frame11() : *
      {
         name_tx.textColor = 16777215;
      }
      
      internal function frame20() : *
      {
         stop();
      }
      
      internal function frame21() : *
      {
         name_tx.textColor = 16777215;
      }
      
      internal function frame30() : *
      {
         stop();
      }
      
      internal function frame40() : *
      {
         stop();
      }
      
      internal function frame50() : *
      {
         stop();
      }
      
      internal function frame60() : *
      {
         stop();
      }
      
      internal function frame70() : *
      {
         stop();
      }
      
      internal function frame71() : *
      {
      }
      
      internal function frame80() : *
      {
         stop();
      }
   }
}

